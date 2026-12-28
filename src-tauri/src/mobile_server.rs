use crate::db::Database;
use crate::downloader;
use crate::logger::DiagLogger;
use crate::lyrics;
use crate::mdns::{self, MDNS_HOSTNAME};
use crate::mobile_html::MOBILE_CLIENT_HTML;
use crate::models::{ArtistSummary, MobileDesktopState, MobileServerStatus, Track};
use crate::spotify;
use crate::stream_proxy::ProxyState;
use crate::tls_cert;
use crate::youtube::{self, YouTubeEngine};
use axum::{
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        Html, IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use futures_util::stream::{self, Stream};
use reqwest::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tauri::{AppHandle, Emitter};
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, oneshot};
use tokio_rustls::TlsAcceptor;
use tower_http::cors::{Any, CorsLayer};

const PREFERRED_PORTS: &[u16] = &[5280, 5282, 5284, 47830, 0];
const PREFERRED_HTTPS_PORTS: &[u16] = &[5281, 5283, 5285, 47831, 0];

struct ActiveServer {
    port: u16,
    https_port: u16,
    lan_ip: String,
    token: String,
    mdns_active: bool,
    https_active: bool,
    shutdown_tx: Option<oneshot::Sender<()>>,
    https_shutdown_tx: Option<oneshot::Sender<()>>,
    mdns_shutdown_tx: Option<oneshot::Sender<()>>,
}

#[derive(Clone)]
struct MobileAppState {
    db: Arc<Database>,
    yt: YouTubeEngine,
    proxy: ProxyState,
    proxy_port: u16,
    http_client: Client,
    token: String,
    require_token: Arc<AtomicBool>,
    lan_ip: String,
    https_port: u16,
    ca_cert_der: Arc<Vec<u8>>,
    desktop_state: Arc<RwLock<MobileDesktopState>>,
    tx: broadcast::Sender<String>,
    connected_clients: Arc<AtomicUsize>,
    app_handle: Arc<Mutex<Option<AppHandle>>>,
    discover_cache: Arc<RwLock<Vec<Track>>>,
}

pub struct MobileServerController {
    db: Arc<Database>,
    yt: YouTubeEngine,
    proxy: ProxyState,
    proxy_port: u16,
    logger: Arc<DiagLogger>,
    desktop_state: Arc<RwLock<MobileDesktopState>>,
    tx: broadcast::Sender<String>,
    connected_clients: Arc<AtomicUsize>,
    app_handle: Arc<Mutex<Option<AppHandle>>>,
    discover_cache: Arc<RwLock<Vec<Track>>>,
    require_token: Arc<AtomicBool>,
    active: Mutex<Option<ActiveServer>>,
}

impl MobileServerController {
    pub fn new(
        db: Arc<Database>,
        yt: YouTubeEngine,
        proxy: ProxyState,
        proxy_port: u16,
        logger: Arc<DiagLogger>,
    ) -> Self {
        let (tx, _) = broadcast::channel(64);
        let initial_favs = db.list_favorite_ids();
        let initial_require_token = db.get_setting("mobile_require_token").as_deref() == Some("1");
        let initial_state = MobileDesktopState {
            favorite_ids: initial_favs,
            volume: 0.5,
            repeat_mode: "off".into(),
            queue_index: -1,
            ..Default::default()
        };
        Self {
            db,
            yt,
            proxy,
            proxy_port,
            logger,
            desktop_state: Arc::new(RwLock::new(initial_state)),
            tx,
            connected_clients: Arc::new(AtomicUsize::new(0)),
            app_handle: Arc::new(Mutex::new(None)),
            discover_cache: Arc::new(RwLock::new(vec![])),
            require_token: Arc::new(AtomicBool::new(initial_require_token)),
            active: Mutex::new(None),
        }
    }

    pub fn set_require_token(&self, required: bool) -> MobileServerStatus {
        self.require_token.store(required, Ordering::SeqCst);
        let _ = self
            .db
            .set_setting("mobile_require_token", if required { "1" } else { "0" });
        self.logger.info(
            "mobile",
            if required {
                "Acceso móvil configurado: requiere token QR"
            } else {
                "Acceso móvil configurado: acceso directo solo por enlace (sin QR)"
            },
        );
        self.status()
    }

    pub fn set_app_handle(&self, handle: AppHandle) {
        if let Ok(mut g) = self.app_handle.lock() {
            *g = Some(handle);
        }
    }

    pub fn is_desktop_playing(&self) -> bool {
        self.desktop_state
            .read()
            .map(|s| s.is_playing)
            .unwrap_or(false)
    }

    pub fn is_running(&self) -> bool {
        self.active.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn mark_desktop_closed(&self) {
        let mut updated: Option<String> = None;
        if let Ok(mut guard) = self.desktop_state.write() {
            if guard.is_playing || guard.is_loading {
                guard.is_playing = false;
                guard.is_loading = false;
                updated = serde_json::to_string(&*guard).ok();
            }
        }
        if let Some(json_str) = updated {
            let _ = self.tx.send(json_str);
        }
    }

    pub fn set_discover_cache(&self, tracks: Vec<Track>) {
        if let Ok(mut g) = self.discover_cache.write() {
            *g = tracks;
        }
    }

    fn get_or_create_token(&self) -> String {
        if let Some(tok) = self.db.get_setting("mobile_auth_token") {
            if tok.len() >= 8 {
                return tok;
            }
        }
        use sha2::{Digest, Sha256};
        let seed = format!(
            "sh_{}_{:?}",
            std::process::id(),
            std::time::SystemTime::now()
        );
        let mut h = Sha256::new();
        h.update(seed.as_bytes());
        let tok: String = h
            .finalize()
            .iter()
            .take(5)
            .map(|b| format!("{:02x}", b))
            .collect();
        let _ = self.db.set_setting("mobile_auth_token", &tok);
        tok
    }

    pub fn status(&self) -> MobileServerStatus {
        let count = self.connected_clients.load(Ordering::Relaxed);
        let req_tok = self.require_token.load(Ordering::Relaxed);
        if let Ok(guard) = self.active.lock() {
            if let Some(ref srv) = *guard {
                let tok_suffix = if req_tok {
                    format!("/?t={}", srv.token)
                } else {
                    String::new()
                };
                let cert_suffix = if req_tok {
                    format!("?t={}", srv.token)
                } else {
                    String::new()
                };
                let mdns_display = format!("http://{MDNS_HOSTNAME}:{}", srv.port);
                let mdns_full = format!("http://{MDNS_HOSTNAME}:{}{tok_suffix}", srv.port);
                let https_host = if srv.mdns_active { MDNS_HOSTNAME } else { &srv.lan_ip };
                let https_display = if srv.https_active {
                    format!("https://{https_host}:{}", srv.https_port)
                } else {
                    String::new()
                };
                let https_full = if srv.https_active {
                    format!("https://{https_host}:{}{tok_suffix}", srv.https_port)
                } else {
                    String::new()
                };
                let https_ip_display = if srv.https_active {
                    format!("https://{}:{}", srv.lan_ip, srv.https_port)
                } else {
                    String::new()
                };
                let https_ip_full = if srv.https_active {
                    format!("https://{}:{}{tok_suffix}", srv.lan_ip, srv.https_port)
                } else {
                    String::new()
                };
                let cert_host = if srv.mdns_active { MDNS_HOSTNAME } else { &srv.lan_ip };
                let cert_setup = format!("http://{cert_host}:{}/seguro{cert_suffix}", srv.port);
                return MobileServerStatus {
                    running: true,
                    port: srv.port,
                    https_port: srv.https_port,
                    lan_ip: srv.lan_ip.clone(),
                    url: format!("http://{}:{}{tok_suffix}", srv.lan_ip, srv.port),
                    display_url: format!("http://{}:{}", srv.lan_ip, srv.port),
                    mdns_host: MDNS_HOSTNAME.into(),
                    mdns_url: mdns_full,
                    mdns_display_url: mdns_display,
                    mdns_active: srv.mdns_active,
                    https_active: srv.https_active,
                    https_url: https_full,
                    https_display_url: https_display,
                    https_ip_url: https_ip_full,
                    https_ip_display_url: https_ip_display,
                    cert_setup_url: cert_setup,
                    token: srv.token.clone(),
                    require_token: req_tok,
                    connected_clients: count,
                };
            }
        }
        let ip = detect_lan_ipv4();
        let tok = self.get_or_create_token();
        MobileServerStatus {
            running: false,
            port: 0,
            https_port: 0,
            lan_ip: ip,
            url: String::new(),
            display_url: String::new(),
            mdns_host: MDNS_HOSTNAME.into(),
            mdns_url: String::new(),
            mdns_display_url: String::new(),
            mdns_active: false,
            https_active: false,
            https_url: String::new(),
            https_display_url: String::new(),
            https_ip_url: String::new(),
            https_ip_display_url: String::new(),
            cert_setup_url: String::new(),
            token: tok,
            require_token: req_tok,
            connected_clients: 0,
        }
    }

    pub async fn start(&self) -> Result<MobileServerStatus, String> {
        {
            if let Ok(guard) = self.active.lock() {
                if guard.is_some() {
                    drop(guard);
                    return Ok(self.status());
                }
            }
        }

        let token = self.get_or_create_token();
        let lan_ip = detect_lan_ipv4();

        let listener = bind_fixed_port_with_retry(PREFERRED_PORTS, &self.logger, "HTTP")
            .await
            .ok_or_else(|| "No se pudo abrir puerto LAN para servidor móvil".to_string())?;
        let port = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .port();

        let http_client = Client::builder()
            .pool_max_idle_per_host(8)
            .tcp_keepalive(Some(std::time::Duration::from_secs(30)))
            .build()
            .map_err(|e| e.to_string())?;

        // Preparar CA local + certificado TLS 1.3 para HTTPS seguro (puerto fijo 5281)
        let ipv4_parsed = lan_ip
            .parse::<std::net::Ipv4Addr>()
            .unwrap_or(std::net::Ipv4Addr::LOCALHOST);
        let tls_bundle_opt = match tls_cert::load_or_create_tls_bundle(&self.db.data_dir, ipv4_parsed) {
            Ok(b) => Some(b),
            Err(e) => {
                self.logger.warn("mobile", "HTTPS local no pudo inicializarse; solo HTTP activo", Some(e));
                None
            }
        };

        let https_listener_opt = if tls_bundle_opt.is_some() {
            bind_fixed_port_with_retry(PREFERRED_HTTPS_PORTS, &self.logger, "HTTPS").await
        } else {
            None
        };
        let https_port = https_listener_opt
            .as_ref()
            .and_then(|l| l.local_addr().ok())
            .map(|a| a.port())
            .unwrap_or(0);
        let https_active = https_port > 0 && tls_bundle_opt.is_some();

        let ca_cert_der = Arc::new(
            tls_bundle_opt
                .as_ref()
                .map(|b| b.ca_cert_der.clone())
                .unwrap_or_default(),
        );

        let state = MobileAppState {
            db: self.db.clone(),
            yt: self.yt.clone(),
            proxy: self.proxy.clone(),
            proxy_port: self.proxy_port,
            http_client,
            token: token.clone(),
            require_token: self.require_token.clone(),
            lan_ip: lan_ip.clone(),
            https_port,
            ca_cert_der,
            desktop_state: self.desktop_state.clone(),
            tx: self.tx.clone(),
            connected_clients: self.connected_clients.clone(),
            app_handle: self.app_handle.clone(),
            discover_cache: self.discover_cache.clone(),
        };

        let cors = CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any);

        let app = Router::new()
            .route("/", get(serve_index))
            .route("/seguro", get(serve_cert_setup_page))
            .route("/ca.crt", get(serve_ca_cert))
            .route("/manifest.webmanifest", get(serve_manifest))
            .route("/api/icon.png", get(serve_app_icon))
            .route("/api/state", get(api_state))
            .route("/api/events", get(api_events))
            .route("/api/library", get(api_library))
            .route("/api/search", get(api_search))
            .route("/api/artist", get(api_artist))
            .route("/api/lyrics", get(api_lyrics))
            .route("/api/cover", get(api_cover))
            .route("/api/local-cover/:name", get(api_local_cover))
            .route("/api/local-file", get(api_local_file))
            .route("/api/audio", get(api_audio))
            .route("/api/download", get(api_download))
            .route("/api/command", post(api_command))
            .route("/api/favorites/toggle", post(api_toggle_favorite))
            .layer(cors)
            .with_state(state);

        let https_app = app.clone();
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = shutdown_rx.await;
                })
                .await;
        });

        // Lanzar servidor HTTPS nativo (TLS 1.3 con rustls + hyper-util) en paralelo
        let https_shutdown_tx = if let (Some(h_listener), Some(bundle)) = (https_listener_opt, tls_bundle_opt) {
            let acceptor = TlsAcceptor::from(bundle.server_config);
            let (htx, mut hrx) = oneshot::channel::<()>();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = &mut hrx => break,
                        accepted = h_listener.accept() => {
                            let Ok((tcp_stream, _peer)) = accepted else { continue };
                            let acc = acceptor.clone();
                            let router_for_conn = https_app.clone();
                            tokio::spawn(async move {
                                let Ok(tls_stream) = acc.accept(tcp_stream).await else { return };
                                let io = hyper_util::rt::TokioIo::new(tls_stream);
                                let svc = hyper::service::service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                                    let router = router_for_conn.clone();
                                    async move {
                                        use tower::ServiceExt;
                                        let (parts, incoming) = req.into_parts();
                                        let axum_req = axum::http::Request::from_parts(parts, Body::new(incoming));
                                        router.oneshot(axum_req).await
                                    }
                                });
                                let _ = hyper_util::server::conn::auto::Builder::new(
                                    hyper_util::rt::TokioExecutor::new(),
                                )
                                .serve_connection(io, svc)
                                .await;
                            });
                        }
                    }
                }
            });
            Some(htx)
        } else {
            None
        };

        // Iniciar anunciador mDNS nativo para solarhaze.local
        let (mdns_active, mdns_shutdown_tx) = match mdns::spawn_mdns_responder(ipv4_parsed, port) {
            Ok(mtx) => (true, Some(mtx)),
            Err(e) => {
                self.logger.warn("mobile", "mDNS solarhaze.local no disponible; usando IP LAN directa", Some(e));
                (false, None)
            }
        };

        {
            if let Ok(mut guard) = self.active.lock() {
                *guard = Some(ActiveServer {
                    port,
                    https_port,
                    lan_ip: lan_ip.clone(),
                    token: token.clone(),
                    mdns_active,
                    https_active,
                    shutdown_tx: Some(shutdown_tx),
                    https_shutdown_tx,
                    mdns_shutdown_tx,
                });
            }
        }

        let _ = self.db.set_setting("mobile_auto_start", "1");
        self.logger.info(
            "mobile",
            &format!(
                "Servidor móvil activo: http://{}:{port}{}",
                if mdns_active { MDNS_HOSTNAME } else { &lan_ip },
                if https_active {
                    format!(" | https://{}:{https_port}", if mdns_active { MDNS_HOSTNAME } else { &lan_ip })
                } else {
                    String::new()
                }
            ),
        );
        Ok(self.status())
    }

    pub fn should_auto_start(&self, started_in_background: bool) -> bool {
        if started_in_background {
            return true;
        }
        match self.db.get_setting("mobile_auto_start").as_deref() {
            Some("1") => true,
            Some("0") => false,
            _ => self.db.is_background_server_enabled(),
        }
    }

    pub fn stop(&self) -> MobileServerStatus {
        let _ = self.db.set_setting("mobile_auto_start", "0");
        self.stop_listeners();
        self.logger.info("mobile", "Servidor móvil detenido");
        self.status()
    }

    /// Detiene listeners al salir del programa SIN desactivar mobile_auto_start en SQLite.
    pub fn stop_for_exit(&self) {
        self.stop_listeners();
    }

    fn stop_listeners(&self) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(mut srv) = guard.take() {
                if let Some(tx) = srv.mdns_shutdown_tx.take() {
                    let _ = tx.send(());
                }
                if let Some(tx) = srv.https_shutdown_tx.take() {
                    let _ = tx.send(());
                }
                if let Some(tx) = srv.shutdown_tx.take() {
                    let _ = tx.send(());
                }
            }
        }
        self.connected_clients.store(0, Ordering::Relaxed);
    }

    pub fn push_desktop_state(&self, mut state: MobileDesktopState) {
        rewrite_track_for_mobile_opt(&mut state.current_track);
        for t in &mut state.queue {
            rewrite_track_for_mobile(t);
        }
        if let Ok(mut guard) = self.desktop_state.write() {
            *guard = state.clone();
        }
        if let Ok(json_str) = serde_json::to_string(&state) {
            let _ = self.tx.send(json_str);
        }
    }
}

fn detect_lan_ipv4() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(local) = sock.local_addr() {
                let ip = local.ip().to_string();
                if !ip.starts_with("127.") && !ip.starts_with("169.254.") {
                    return ip;
                }
            }
        }
    }
    "127.0.0.1".into()
}

fn rewrite_track_for_mobile_opt(opt: &mut Option<Track>) {
    if let Some(ref mut t) = opt {
        rewrite_track_for_mobile(t);
    }
}

fn rewrite_cover_url_for_mobile(cov: &mut Option<String>) {
    if let Some(ref c) = cov {
        if c.starts_with("http://127.0.0.1:") {
            if let Some(idx) = c.find("/cover/") {
                let name = &c[idx + 7..];
                *cov = Some(format!("/api/local-cover/{name}"));
            } else if let Some(idx) = c.find("/local?p=") {
                let tail = &c[idx + 9..];
                *cov = Some(format!("/api/local-file?p={tail}"));
            }
        }
    }
}

fn rewrite_track_for_mobile(t: &mut Track) {
    rewrite_cover_url_for_mobile(&mut t.cover);
}

fn check_auth_req(state: &MobileAppState, headers: &HeaderMap, query_token: Option<&str>) -> bool {
    if !state.require_token.load(Ordering::Relaxed) {
        return true;
    }
    check_auth(headers, query_token, &state.token)
}

fn check_auth(headers: &HeaderMap, query_token: Option<&str>, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    if let Some(qt) = query_token {
        if qt == expected {
            return true;
        }
    }
    if let Some(ht) = headers.get("x-solar-token").and_then(|v| v.to_str().ok()) {
        if ht == expected {
            return true;
        }
    }
    if let Some(cookie) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie.split(';') {
            let p = part.trim();
            if let Some(val) = p.strip_prefix("sh_mobile_tok=") {
                if val.trim() == expected {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Deserialize)]
struct TokenQuery {
    t: Option<String>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    t: Option<String>,
}

#[derive(Deserialize)]
struct ArtistQuery {
    name: Option<String>,
    #[serde(rename = "browseId")]
    browse_id: Option<String>,
    t: Option<String>,
}

#[derive(Deserialize)]
struct LyricsQuery {
    title: Option<String>,
    artist: Option<String>,
    duration: Option<f64>,
    translate: Option<String>,
    lang: Option<String>,
    t: Option<String>,
}

#[derive(Deserialize)]
struct CoverQuery {
    url: Option<String>,
    t: Option<String>,
}

#[derive(Deserialize)]
struct LocalFileQuery {
    p: String,
    t: Option<String>,
}

#[derive(Deserialize)]
struct AudioQuery {
    id: Option<String>,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    cover: Option<String>,
    #[serde(rename = "videoId")]
    video_id: Option<String>,
    #[serde(rename = "isOnline")]
    is_online: Option<String>,
    duration: Option<f64>,
    t: Option<String>,
}

async fn serve_ca_cert(State(state): State<MobileAppState>) -> impl IntoResponse {
    if state.ca_cert_der.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/x-x509-ca-cert")
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"SolarHaze-CA.crt\"",
        )
        .body(Body::from((*state.ca_cert_der).clone()))
        .unwrap()
}

fn prefers_spanish(headers: &HeaderMap, state: &MobileAppState) -> bool {
    if let Ok(g) = state.desktop_state.read() {
        if let Some(ref lang) = g.ui_lang {
            let low = lang.trim().to_lowercase();
            if low == "es" {
                return true;
            }
            if low == "en" {
                return false;
            }
        }
    }
    if let Some(al) = headers.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()) {
        if let Some(first) = al.split(',').next() {
            return first.trim().to_lowercase().starts_with("es");
        }
    }
    state.yt.current_language() == "es"
}

/// Página móvil limpia (100 % SVG, cero emojis) para instalar el certificado CA local UNA sola vez
/// y abrir https://solarhaze.local:5281 con candado HTTPS real y modo app a pantalla completa.
async fn serve_cert_setup_page(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> impl IntoResponse {
    let tok = q.t.as_deref().unwrap_or(&state.token);
    let is_es = prefers_spanish(&headers, &state);
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .and_then(|h| h.split(':').next())
        .filter(|h| !h.is_empty())
        .unwrap_or(MDNS_HOSTNAME);
    let req_tok = state.require_token.load(Ordering::Relaxed);
    let https_target = if req_tok {
        format!(
            "https://{host}:{}/?t={}",
            if state.https_port > 0 { state.https_port } else { 5281 },
            urlencoding::encode(tok)
        )
    } else {
        format!(
            "https://{host}:{}/",
            if state.https_port > 0 { state.https_port } else { 5281 }
        )
    };
    let (html_lang, page_title, heading, subtitle, dl_btn, android_h, android_s1, android_s2, android_s3, ios_h, ios_s1, ios_s2, open_btn, footer) = if is_es {
        (
            "es",
            "Activar HTTPS Seguro · SolarHaze",
            "Activar HTTPS Seguro",
            "Instala el certificado privado de tu PC <b>una sola vez</b> para eliminar el aviso “No seguro” y poder instalar SolarHaze a pantalla completa.",
            "1. Descargar Certificado SolarHaze (.crt)",
            "En Android (Chrome)",
            "Abre <b>Ajustes → Seguridad y privacidad → Más ajustes de seguridad → Encriptación y credenciales</b>.",
            "Toca <b>Instalar certificado → Certificado de CA</b> (acepta “Instalar de todos modos”) y elige <b>SolarHaze-CA.crt</b>.",
            "Vuelve aquí y pulsa el botón verde de abajo.",
            "En iPhone / iPad (Safari)",
            "Acepta el perfil descargado → <b>Ajustes → Perfil descargado → Instalar</b>.",
            "Ve a <b>Ajustes → General → Información → Confianza en certificados</b> y activa <b>SolarHaze Local Root CA</b>.",
            "2. Abrir SolarHaze Seguro (HTTPS)",
            "100 % local en tu Wi-Fi · TLS 1.3 · Sin servidores externos.",
        )
    } else {
        (
            "en",
            "Enable Secure HTTPS · SolarHaze",
            "Enable Secure HTTPS",
            "Install your PC's private certificate <b>just once</b> to remove the “Not Secure” warning and install SolarHaze fullscreen.",
            "1. Download SolarHaze Certificate (.crt)",
            "On Android (Chrome)",
            "Open <b>Settings → Security &amp; privacy → More security settings → Encryption &amp; credentials</b>.",
            "Tap <b>Install a certificate → CA certificate</b> (accept “Install anyway”) and pick <b>SolarHaze-CA.crt</b>.",
            "Return here and tap the green button below.",
            "On iPhone / iPad (Safari)",
            "Allow the downloaded profile → <b>Settings → Profile Downloaded → Install</b>.",
            "Go to <b>Settings → General → About → Certificate Trust Settings</b> and enable <b>SolarHaze Local Root CA</b>.",
            "2. Open Secure SolarHaze (HTTPS)",
            "100% local on your Wi-Fi · TLS 1.3 · No external servers.",
        )
    };
    let html = format!(
        r##"<!doctype html>
<html lang="{html_lang}">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
<title>{page_title}</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; min-height: 100dvh; padding: 20px 16px 32px;
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", "Segoe UI", sans-serif;
    color: #f8fcff;
    background: radial-gradient(circle at 20% 15%, rgba(56,189,248,0.65), transparent 48%),
                radial-gradient(circle at 82% 25%, rgba(244,114,182,0.48), transparent 48%),
                linear-gradient(155deg, #0b1f38 0%, #131331 100%);
  }}
  .card {{
    max-width: 440px; margin: 0 auto; padding: 22px 18px; border-radius: 24px;
    background: linear-gradient(160deg, rgba(255,255,255,0.20), rgba(15,35,68,0.42));
    border: 1.5px solid rgba(255,255,255,0.42); backdrop-filter: blur(22px);
    box-shadow: 0 20px 44px rgba(0,16,44,0.45);
  }}
  .badge {{
    width: 50px; height: 50px; margin: 0 auto 12px; border-radius: 999px;
    display: flex; align-items: center; justify-content: center;
    background: linear-gradient(135deg, #10b981, #38bdf8); border: 1.5px solid rgba(255,255,255,0.7);
  }}
  h1 {{ margin: 0; text-align: center; font-size: 20px; font-weight: 900; }}
  p.sub {{ text-align: center; font-size: 12.5px; color: rgba(255,255,255,0.78); line-height: 1.45; margin: 6px 0 18px; }}
  .btn {{
    display: flex; align-items: center; justify-content: center; gap: 8px;
    width: 100%; padding: 13px 16px; border-radius: 999px; text-decoration: none;
    font-size: 13.5px; font-weight: 800; cursor: pointer; border: 1.5px solid rgba(255,255,255,0.75);
  }}
  .btn-primary {{ background: linear-gradient(180deg, rgba(255,255,255,0.96), rgba(186,230,253,0.88)); color: #0b2447; }}
  .btn-https {{ margin-top: 12px; background: linear-gradient(180deg, #34d399, #059669); color: #ffffff; }}
  .steps {{ margin-top: 16px; padding: 14px; border-radius: 16px; background: rgba(0,0,0,0.24); border: 1px solid rgba(255,255,255,0.18); font-size: 12.5px; line-height: 1.55; color: rgba(255,255,255,0.88); }}
  .steps h2 {{ margin: 0 0 6px; font-size: 12px; text-transform: uppercase; letter-spacing: 0.08em; color: #7dd3fc; }}
  .steps ol {{ margin: 0; padding-left: 18px; }}
  .steps li {{ margin-bottom: 5px; }}
  .small {{ text-align: center; font-size: 11px; color: rgba(255,255,255,0.6); margin-top: 14px; }}
</style>
</head>
<body>
  <div class="card">
    <div class="badge">
      <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l7 3v5c0 4.6-3 8.5-7 10-4-1.5-7-5.4-7-10V6l7-3z"/><path d="M9 12l2 2 4-4"/></svg>
    </div>
    <h1>{heading}</h1>
    <p class="sub">{subtitle}</p>

    <a class="btn btn-primary" href="/ca.crt">
      <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4.5v10.5m0 0l-4-4m4 4l4-4M5.5 19.5h13"/></svg>
      <span>{dl_btn}</span>
    </a>

    <div class="steps">
      <h2>{android_h}</h2>
      <ol>
        <li>{android_s1}</li>
        <li>{android_s2}</li>
        <li>{android_s3}</li>
      </ol>
      <h2 style="margin-top:12px;">{ios_h}</h2>
      <ol>
        <li>{ios_s1}</li>
        <li>{ios_s2}</li>
      </ol>
    </div>

    <a class="btn btn-https" href="{https_target}">
      <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/></svg>
      <span>{open_btn}</span>
    </a>

    <p class="small">{footer}</p>
  </div>
</body>
</html>"##
    );
    Html(html).into_response()
}

async fn serve_manifest(
    State(state): State<MobileAppState>,
    Query(q): Query<TokenQuery>,
) -> impl IntoResponse {
    let req_tok = state.require_token.load(Ordering::Relaxed);
    let tok = q.t.unwrap_or_else(|| state.token.clone());
    let start_url = if req_tok {
        format!("/?t={tok}")
    } else {
        "/".to_string()
    };
    let manifest = json!({
        "name": "SolarHaze",
        "short_name": "SolarHaze",
        "start_url": start_url,
        "display": "standalone",
        "orientation": "portrait",
        "background_color": "#091b2c",
        "theme_color": "#091b2c",
        "icons": [
            {
                "src": "/api/icon.png",
                "sizes": "512x512",
                "type": "image/png",
                "purpose": "any maskable"
            }
        ]
    });
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/manifest+json; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(manifest.to_string()))
        .unwrap()
}

async fn serve_app_icon() -> impl IntoResponse {
    static ICON_BYTES: &[u8] = include_bytes!("../../src/assets/solar-emblem.png");
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/png")
        .header(header::CACHE_CONTROL, "public, max-age=604800")
        .body(Body::from(ICON_BYTES))
        .unwrap()
}

async fn serve_index(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        let is_es = prefers_spanish(&headers, &state);
        let (title, msg) = if is_es {
            ("SolarHaze Móvil", "Escanea el código QR desde SolarHaze en tu PC para autorizar este dispositivo.")
        } else {
            ("SolarHaze Mobile", "Scan the QR code from SolarHaze on your PC to authorize this device.")
        };
        return (
            StatusCode::UNAUTHORIZED,
            Html(format!("<!doctype html><html><body style='background:#091b2c;color:#fff;font-family:sans-serif;display:flex;align-items:center;justify-content:center;height:100vh;text-align:center;padding:24px;'><div><h2>{title}</h2><p>{msg}</p></div></body></html>")),
        )
            .into_response();
    }
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8");
    if state.require_token.load(Ordering::Relaxed) {
        let cookie = format!(
            "sh_mobile_tok={}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000",
            state.token
        );
        builder = builder.header(header::SET_COOKIE, cookie);
    }
    builder.body(Body::from(MOBILE_CLIENT_HTML)).unwrap()
}

async fn api_state(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let snap = state
        .desktop_state
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    Json(snap).into_response()
}

struct ClientGuard(Arc<AtomicUsize>);
impl Drop for ClientGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn api_events(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, StatusCode> {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    state.connected_clients.fetch_add(1, Ordering::Relaxed);
    let guard = Arc::new(ClientGuard(state.connected_clients.clone()));
    let rx = state.tx.subscribe();
    let initial = state
        .desktop_state
        .read()
        .ok()
        .and_then(|g| serde_json::to_string(&*g).ok());

    let stream = stream::unfold((rx, initial, guard), |(mut rx, mut init, guard)| async move {
        if let Some(first) = init.take() {
            return Some((Ok(Event::default().data(first)), (rx, None, guard)));
        }
        loop {
            match rx.recv().await {
                Ok(msg) => return Some((Ok(Event::default().data(msg)), (rx, None, guard))),
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(std::time::Duration::from_secs(15))))
}

async fn api_library(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut favorites = state.db.list_favorites().unwrap_or_default();
    let mut downloads = state.db.list_downloads().unwrap_or_default();
    let mut history = state.db.list_history().unwrap_or_default();
    let mut local = state.db.list_local_tracks(None).unwrap_or_default();
    local.truncate(120);

    let mut discover = state
        .discover_cache
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    if discover.is_empty() {
        let saved_pl = state.db.get_setting("discover_playlist_url");
        if let Ok(dw) = spotify::fetch_discover_weekly(&state.yt.client, saved_pl.as_deref()).await {
            if !dw.tracks.is_empty() {
                if let Ok(mut g) = state.discover_cache.write() {
                    *g = dw.tracks.clone();
                }
            }
            discover = dw.tracks;
        }
    }

    for list in [
        &mut favorites,
        &mut downloads,
        &mut history,
        &mut local,
        &mut discover,
    ] {
        for t in list.iter_mut() {
            rewrite_track_for_mobile(t);
        }
    }

    Json(json!({
        "favorites": favorites,
        "downloads": downloads,
        "history": history,
        "local": local,
        "discover": discover,
    }))
    .into_response()
}

async fn api_search(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<SearchQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let term = q.q.unwrap_or_default().trim().to_string();
    if term.is_empty() {
        return Json(json!({
            "local_tracks": [],
            "online_tracks": [],
            "online_artists": [],
            "online_albums": [],
            "online_error": null,
        }))
        .into_response();
    }

    let db_local = state.db.clone();
    let term_local = term.clone();
    let mut local_tracks = tokio::task::spawn_blocking(move || db_local.search_local_tracks(&term_local))
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    let (mut online_tracks, mut online_artists, online_albums, online_error) =
        match state.yt.search_music(&term).await {
            Ok((t, a, al)) => (t, a, al, None),
            Err(e) => (vec![], vec![], vec![], Some(e)),
        };

    // Unificar carátula/duración canónica si ya está descargada localmente
    for t in &mut online_tracks {
        if let Some((_, _, _, dl_cov, dl_dur)) =
            state
                .db
                .find_local_download_meta(&t.artist, &t.title, t.video_id.as_deref())
        {
            if let Some(cov) = dl_cov {
                if !youtube::is_youtube_video_thumb(Some(cov.as_str())) {
                    t.cover = Some(cov);
                }
            }
            if dl_dur > 0.5 {
                t.duration_seconds = dl_dur;
            }
        }
    }

    // Incluir artistas locales coincidentes si no aparecen ya en los resultados online
    let term_low = term.to_lowercase();
    let mut seen_artists: std::collections::HashSet<String> = online_artists
        .iter()
        .map(|a| a.name.trim().to_lowercase())
        .collect();
    for lt in &local_tracks {
        let a_name = lt.artist.trim();
        let a_low = a_name.to_lowercase();
        if !a_name.is_empty() && a_low.contains(&term_low) && seen_artists.insert(a_low) {
            let mut thumb = lt.cover.clone();
            rewrite_cover_url_for_mobile(&mut thumb);
            online_artists.push(ArtistSummary {
                name: a_name.to_string(),
                browse_id: None,
                thumbnail: thumb,
                subscribers: None,
                is_online: false,
                track_count: 1,
            });
        }
    }

    for t in &mut local_tracks {
        rewrite_track_for_mobile(t);
    }
    for t in &mut online_tracks {
        rewrite_track_for_mobile(t);
    }
    for a in &mut online_artists {
        rewrite_cover_url_for_mobile(&mut a.thumbnail);
    }

    Json(json!({
        "local_tracks": local_tracks,
        "online_tracks": online_tracks,
        "online_artists": online_artists,
        "online_albums": online_albums,
        "online_error": online_error,
    }))
    .into_response()
}

async fn api_artist(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<ArtistQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let name = q.name.unwrap_or_default().trim().to_string();
    let browse_id = q
        .browse_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if name.is_empty() && browse_id.is_none() {
        return StatusCode::BAD_REQUEST.into_response();
    }

    match spotify::fetch_artist_profile(&state.yt, &state.db, &name, browse_id.as_deref()).await {
        Ok(mut prof) => {
            rewrite_cover_url_for_mobile(&mut prof.avatar);
            rewrite_cover_url_for_mobile(&mut prof.banner);
            for t in &mut prof.songs {
                rewrite_track_for_mobile(t);
            }
            Json(prof).into_response()
        }
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": e })),
        )
            .into_response(),
    }
}

async fn api_lyrics(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<LyricsQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let title = q.title.unwrap_or_default();
    let artist = q.artist.unwrap_or_default();
    let dur = q.duration.unwrap_or(0.0);
    let Ok(lyr) = lyrics::fetch_lyrics(&state.yt.client, &title, &artist, dur).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut translated = None;
    if q.translate.as_deref() == Some("1") && !lyr.lines.is_empty() {
        let target_lang = q
            .lang
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"))
            .map(|s| s.to_lowercase())
            .or_else(|| {
                state
                    .desktop_state
                    .read()
                    .ok()
                    .and_then(|g| g.lyrics_lang.clone())
                    .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("auto"))
            })
            .or_else(|| {
                let p = state.db.get_user_preferences();
                (!p.lyrics_lang.eq_ignore_ascii_case("auto")).then_some(p.lyrics_lang)
            })
            .unwrap_or_else(|| state.yt.current_language());
        let key = format!("{}::{}", artist.to_lowercase(), title.to_lowercase());
        translated = lyrics::translate_and_romanize_lyrics(
            &state.yt.client,
            &state.db,
            &key,
            &lyr.lines,
            &target_lang,
        )
        .await
        .ok();
    }
    Json(json!({
        "synced": lyr.synced,
        "lines": lyr.lines,
        "plain": lyr.plain,
        "source": lyr.source,
        "translated": translated,
    }))
    .into_response()
}

async fn api_cover(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<CoverQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(url) = q.url else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Ok(resp) = state
        .http_client
        .get(&url)
        .header(
            header::USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
    else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let ct = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();
    match resp.bytes().await {
        Ok(b) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, ct)
            .header(header::CACHE_CONTROL, "public, max-age=86400")
            .body(Body::from(b))
            .unwrap(),
        Err(_) => StatusCode::BAD_GATEWAY.into_response(),
    }
}

async fn api_local_cover(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    AxumPath(name): AxumPath<String>,
    Query(q): Query<TokenQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if name.contains("..") || name.contains('/') || name.contains('\\') {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let path = state.db.covers_dir.join(&name);
    match tokio::fs::read(&path).await {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime_for_path(&path))
            .header(header::CACHE_CONTROL, "public, max-age=86400")
            .body(Body::from(bytes))
            .unwrap(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn api_local_file(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<LocalFileQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Ok(bytes) = URL_SAFE_NO_PAD.decode(q.p.as_bytes()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Ok(decoded) = String::from_utf8(bytes) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    stream_file_range(&PathBuf::from(decoded), &headers).await
}

async fn api_audio(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<AudioQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let id = q.id.unwrap_or_default();
    let title = q.title.unwrap_or_default();
    let artist = q.artist.unwrap_or_default();
    let video_id = q.video_id.filter(|v| !v.trim().is_empty());

    // 1. Archivo local por ID o descarga offline previa (0 ms!)
    if !id.is_empty() {
        if let Some(fp) = state.db.find_file_path_by_id(&id) {
            return stream_file_range(&PathBuf::from(fp), &headers).await;
        }
    }
    if let Some((dl_path, _, _)) = state
        .db
        .find_local_download(&artist, &title, video_id.as_deref())
    {
        return stream_file_range(&PathBuf::from(dl_path), &headers).await;
    }

    // 2. Resolver vía motor rápido Rust YouTubeEngine (~100 ms) y hacer proxy Range HTTP 206
    let track = Track {
        id: if id.is_empty() {
            video_id.clone().unwrap_or_else(|| format!("mob_{title}"))
        } else {
            id
        },
        title,
        artist,
        album: String::new(),
        duration_seconds: q.duration.unwrap_or(0.0),
        cover: None,
        file_path: None,
        folder_id: None,
        is_online: q.is_online.as_deref() != Some("0"),
        is_spotify: false,
        is_download: false,
        video_id,
        source: Some("YouTube Music".into()),
        format: None,
        play_count: 0,
        added_at: None,
    };

    let Ok(resolved) = state
        .yt
        .resolve_stream(&state.db, &state.proxy, state.proxy_port, &track, false)
        .await
    else {
        return StatusCode::BAD_GATEWAY.into_response();
    };

    let Some(raw_url) = resolved.raw_url else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let mut req = state.http_client.get(&raw_url).header(
        header::USER_AGENT,
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
    );
    if let Some(range) = headers.get(header::RANGE) {
        req = req.header(header::RANGE, range.clone());
    }
    let Ok(upstream) = req.send().await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };

    let status = upstream.status();
    let mut builder = Response::builder().status(status);
    let mut has_accept = false;
    for h in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
    ] {
        if let Some(v) = upstream.headers().get(&h) {
            if h == header::ACCEPT_RANGES {
                has_accept = true;
            }
            builder = builder.header(h, v.clone());
        }
    }
    if !has_accept {
        builder = builder.header(header::ACCEPT_RANGES, "bytes");
    }
    builder
        .body(Body::from_stream(upstream.bytes_stream()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn sanitize_dl_filename(artist: &str, title: &str, ext: &str) -> String {
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| match c {
                '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\r' | '\n' => '_',
                _ => c,
            })
            .collect::<String>()
            .trim()
            .chars()
            .take(70)
            .collect()
    };
    let a = clean(artist);
    let t = clean(title);
    let base = if !a.is_empty() && !t.is_empty() {
        format!("{a} - {t}")
    } else if !t.is_empty() {
        t
    } else {
        "SolarHaze-Track".into()
    };
    format!("{base}.{ext}")
}

/// Descarga ultrarrápida (~0.4 s) al teléfono CON metadatos completos incrustados
/// (Título, Artista, Álbum, Carátula HD y Letras sincronizadas LRC).
async fn api_download(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<AudioQuery>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let id = q.id.unwrap_or_default();
    let mut title = q.title.unwrap_or_default();
    let mut artist = q.artist.unwrap_or_default();
    let mut album = q.album.unwrap_or_default();
    let mut cover = q.cover.filter(|c| !c.trim().is_empty());
    let video_id = q.video_id.filter(|v| !v.trim().is_empty());

    // Completar portada/álbum desde el estado actual o biblioteca si el query no los trajo
    if cover.is_none() || album.is_empty() {
        if let Ok(ds) = state.desktop_state.read() {
            if let Some(ref cur) = ds.current_track {
                if cur.id == id || (cur.title.eq_ignore_ascii_case(&title) && !title.is_empty()) {
                    if cover.is_none() {
                        cover = cur.cover.clone();
                    }
                    if album.is_empty() {
                        album = cur.album.clone();
                    }
                    if title.is_empty() {
                        title = cur.title.clone();
                    }
                    if artist.is_empty() {
                        artist = cur.artist.clone();
                    }
                }
            }
        }
    }

    // 1. Si es un archivo local de la biblioteca del PC, enviarlo directo desde disco a velocidad LAN
    let file_to_send: PathBuf = if !id.is_empty() && q.is_online.as_deref() == Some("0") {
        match state.db.find_file_path_by_id(&id) {
            Some(fp) => PathBuf::from(fp),
            None => return StatusCode::NOT_FOUND.into_response(),
        }
    } else {
        // 2. Descarga turbo paralela (4×512 KB ~250 ms) + incrustación de Título, Artista, Álbum, Carátula y Letras
        let track = Track {
            id: if id.is_empty() {
                video_id.clone().unwrap_or_else(|| format!("mob_{title}"))
            } else {
                id
            },
            title: title.clone(),
            artist: artist.clone(),
            album: album.clone(),
            duration_seconds: q.duration.unwrap_or(0.0),
            cover,
            file_path: None,
            folder_id: None,
            is_online: true,
            is_spotify: false,
            is_download: false,
            video_id,
            source: Some("YouTube Music".into()),
            format: None,
            play_count: 0,
            added_at: None,
        };
        match downloader::download_track_offline(
            &state.db,
            &state.yt,
            &state.proxy,
            state.proxy_port,
            &track,
        )
        .await
        {
            Ok(p) => PathBuf::from(p),
            Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
        }
    };

    let Ok(file) = File::open(&file_to_send).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let ext = file_to_send
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("m4a");
    let fname = sanitize_dl_filename(&artist, &title, ext);
    let encoded_fname = urlencoding::encode(&fname);
    let ascii_fallback: String = fname
        .chars()
        .map(|c| if c.is_ascii() && c != '"' && c != '\\' { c } else { '_' })
        .collect();
    let mime = mime_for_path(&file_to_send);
    let stream = tokio_util::io::ReaderStream::new(file);
    let mut b = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(
            header::CONTENT_DISPOSITION,
            format!(
                "attachment; filename=\"{ascii_fallback}\"; filename*=UTF-8''{encoded_fname}"
            ),
        );
    if let Ok(meta) = tokio::fs::metadata(&file_to_send).await {
        b = b.header(header::CONTENT_LENGTH, meta.len());
    }
    b.body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn api_command(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
    Json(payload): Json<Value>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if let Ok(guard) = state.app_handle.lock() {
        if let Some(ref handle) = *guard {
            let _ = handle.emit("mobile-command", payload);
        }
    }
    Json(json!({ "ok": true })).into_response()
}

async fn api_toggle_favorite(
    State(state): State<MobileAppState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
    Json(track): Json<Track>,
) -> impl IntoResponse {
    if !check_auth_req(&state, &headers, q.t.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let added = match state.db.toggle_favorite(&track) {
        Ok(a) => a,
        Err(e) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response();
        }
    };
    let fav_ids = state.db.list_favorite_ids();
    if let Ok(mut ds) = state.desktop_state.write() {
        ds.favorite_ids = fav_ids.clone();
        if let Ok(json_str) = serde_json::to_string(&*ds) {
            let _ = state.tx.send(json_str);
        }
    }
    if let Ok(guard) = state.app_handle.lock() {
        if let Some(ref handle) = *guard {
            let _ = handle.emit("mobile-command", json!({ "action": "favorites_changed" }));
        }
    }
    Json(json!({
        "ok": true,
        "added": added,
        "favorite_ids": fav_ids,
    }))
    .into_response()
}

fn mime_for_path(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("mp3") => "audio/mpeg",
        Some("flac") => "audio/flac",
        Some("wav") => "audio/wav",
        Some("m4a") | Some("mp4") | Some("aac") => "audio/mp4",
        Some("ogg") | Some("opus") => "audio/ogg",
        Some("webm") => "audio/webm",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        _ => "application/octet-stream",
    }
}

async fn stream_file_range(path: &std::path::Path, headers: &HeaderMap) -> Response {
    let Ok(meta) = tokio::fs::metadata(path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !meta.is_file() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let total = meta.len();
    let mime = mime_for_path(path);
    let Ok(mut file) = File::open(path).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    if let Some(range_hdr) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        if let Some(spec) = range_hdr.strip_prefix("bytes=") {
            let parts: Vec<&str> = spec.split('-').collect();
            let start: u64 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(0);
            let mut end: u64 = parts
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| total.saturating_sub(1));
            if end >= total {
                end = total.saturating_sub(1);
            }
            if start <= end && start < total {
                let len = end - start + 1;
                if file.seek(std::io::SeekFrom::Start(start)).await.is_ok() {
                    let mut buf = vec![0u8; len.min(2 * 1024 * 1024) as usize];
                    let actual_end = start + buf.len() as u64 - 1;
                    if file.read_exact(&mut buf).await.is_ok() {
                        return Response::builder()
                            .status(StatusCode::PARTIAL_CONTENT)
                            .header(header::CONTENT_TYPE, mime)
                            .header(header::ACCEPT_RANGES, "bytes")
                            .header(header::CONTENT_LENGTH, buf.len())
                            .header(
                                header::CONTENT_RANGE,
                                format!("bytes {start}-{actual_end}/{total}"),
                            )
                            .body(Body::from(buf))
                            .unwrap();
                    }
                }
            }
        }
    }

    let stream = tokio_util::io::ReaderStream::new(file);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, total)
        .body(Body::from_stream(stream))
        .unwrap()
}

fn bind_tcp_listener_std(port: u16) -> std::io::Result<TcpListener> {
    use socket2::{Domain, Protocol, Socket, Type};

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    // En Unix SO_REUSEADDR permite reutilizar sockets en TIME_WAIT sin secuestrar puertos activos.
    // En Windows NO activamos SO_REUSEADDR para evitar colisión silenciosa con otro proceso escuchando.
    #[cfg(unix)]
    {
        let _ = socket.set_reuse_address(true);
    }
    socket.bind(&addr.into())?;
    socket.listen(128)?;
    socket.set_nonblocking(true)?;
    let std_listener: std::net::TcpListener = socket.into();
    TcpListener::from_std(std_listener)
}

/// Intenta fijar el puerto principal (ej. 5280 HTTP / 5281 HTTPS) con reintentos breves (12 × 150 ms = 1,8 s)
/// para absorber cierres recientes / reinicios rápidos sin saltar a 5282/5283.
async fn bind_fixed_port_with_retry(
    ports: &[u16],
    logger: &DiagLogger,
    label: &str,
) -> Option<TcpListener> {
    if let Some(&primary) = ports.first() {
        for attempt in 0..12 {
            if let Ok(listener) = bind_tcp_listener_std(primary) {
                if attempt > 0 {
                    logger.info(
                        "mobile",
                        &format!(
                            "Puerto fijo {label} :{primary} asegurado tras {} reintento(s)",
                            attempt
                        ),
                    );
                }
                return Some(listener);
            }
            if attempt < 11 {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            }
        }
        logger.warn(
            "mobile",
            &format!("Puerto fijo {label} :{primary} ocupado por otro proceso tras 1,8 s; probando respaldo"),
            None,
        );
    }

    for &fallback in ports.iter().skip(1) {
        if let Ok(listener) = bind_tcp_listener_std(fallback) {
            return Some(listener);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_bind_fixed_port_with_retry_keeps_primary_port() {
        let tmp_dir = std::env::temp_dir().join("solarhaze-test-port-retry");
        let _ = std::fs::create_dir_all(&tmp_dir);
        let logger = DiagLogger::new(&tmp_dir);

        // Reservar un puerto efímero y liberarlo 300 ms después para simular reinicio rápido
        let blocker = std::net::TcpListener::bind("0.0.0.0:0").expect("ephemeral bind");
        let target_port = blocker.local_addr().unwrap().port();
        let fallback_port = target_port.saturating_add(1);

        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            drop(blocker);
        });

        let ports = [target_port, fallback_port, 0];
        let bound = bind_fixed_port_with_retry(&ports, &logger, "TEST")
            .await
            .expect("must bind primary port after release");
        assert_eq!(bound.local_addr().unwrap().port(), target_port);
    }

    #[test]
    fn test_mobile_html_has_voice_search_artist_profile_and_zero_emojis() {
        assert!(MOBILE_CLIENT_HTML.contains("id=\"btnVoiceMic\""));
        assert!(!MOBILE_CLIENT_HTML.contains("id=\"btnVoiceLang\""));
        assert!(!MOBILE_CLIENT_HTML.contains("id=\"btnModePc\""));
        assert!(!MOBILE_CLIENT_HTML.contains("id=\"pcVolRow\""));
        assert!(MOBILE_CLIENT_HTML.contains("en-US"));
        assert!(MOBILE_CLIENT_HTML.contains("SpeechRecognition"));
        assert!(MOBILE_CLIENT_HTML.contains("id=\"view-artist\""));
        assert!(MOBILE_CLIENT_HTML.contains("/api/artist?"));
        assert!(MOBILE_CLIENT_HTML.contains("online_artists"));
        // Garantizar 0 emojis en la interfaz móvil
        for ch in MOBILE_CLIENT_HTML.chars() {
            let cp = ch as u32;
            assert!(
                !(0x1F300..=0x1FAFF).contains(&cp),
                "Emoji no permitido encontrado en MOBILE_CLIENT_HTML: U+{cp:04X}"
            );
        }
    }

    #[tokio::test]
    async fn test_mobile_api_search_returns_artists_and_artist_endpoint_works() {
        use axum::body::to_bytes;
        use tower::ServiceExt;

        let db = Arc::new(Database::open_in_memory().unwrap());
        db.upsert_tracks_batch(&[Track {
            id: "loc_tvg_1".into(),
            title: "Lovers Rock".into(),
            artist: "TV Girl".into(),
            album: "French Exit".into(),
            duration_seconds: 213.0,
            cover: Some("http://127.0.0.1:50000/cover/sample.jpg".into()),
            file_path: Some("/music/tvgirl.mp3".into()),
            folder_id: Some(1),
            is_online: false,
            is_spotify: false,
            is_download: false,
            video_id: None,
            source: Some("Local".into()),
            format: Some("MP3".into()),
            play_count: 1,
            added_at: None,
        }])
        .unwrap();

        let client = Client::builder().build().unwrap();
        let (proxy_port, proxy) =
            crate::stream_proxy::start_local_audio_server(db.covers_dir.clone(), client.clone())
                .await
                .unwrap();
        let yt = YouTubeEngine::new(client.clone());
        let (tx, _) = broadcast::channel(8);

        let require_token = Arc::new(AtomicBool::new(false));
        let state = MobileAppState {
            db,
            yt,
            proxy,
            proxy_port,
            http_client: client,
            token: "testtok99".into(),
            require_token: require_token.clone(),
            lan_ip: "127.0.0.1".into(),
            https_port: 5281,
            ca_cert_der: Arc::new(vec![]),
            desktop_state: Arc::new(RwLock::new(MobileDesktopState::default())),
            tx,
            connected_clients: Arc::new(AtomicUsize::new(0)),
            app_handle: Arc::new(Mutex::new(None)),
            discover_cache: Arc::new(RwLock::new(vec![])),
        };

        let app = Router::new()
            .route("/", get(serve_index))
            .route("/manifest.webmanifest", get(serve_manifest))
            .route("/api/search", get(api_search))
            .route("/api/artist", get(api_artist))
            .with_state(state);

        // 1. En modo enlace directo (require_token=false, por defecto), / y /api/search responden 200 SIN ?t=
        let direct_index = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(direct_index.status(), StatusCode::OK);

        let manifest_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/manifest.webmanifest")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let manifest_body = to_bytes(manifest_resp.into_body(), 1024 * 64).await.unwrap();
        let manifest_json: Value = serde_json::from_slice(&manifest_body).unwrap();
        assert_eq!(manifest_json.get("start_url").and_then(|v| v.as_str()), Some("/"));

        let search_resp = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/search?q=TV%20Girl")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(search_resp.status(), StatusCode::OK);
        let search_body = to_bytes(search_resp.into_body(), 2 * 1024 * 1024).await.unwrap();
        let search_json: Value = serde_json::from_slice(&search_body).unwrap();
        assert!(search_json.get("local_tracks").and_then(|v| v.as_array()).is_some());
        assert!(search_json.get("online_tracks").and_then(|v| v.as_array()).is_some());
        let artists = search_json
            .get("online_artists")
            .and_then(|v| v.as_array())
            .expect("online_artists must exist");
        assert!(!artists.is_empty(), "TV Girl search must return at least 1 artist");
        assert!(search_json.get("online_albums").and_then(|v| v.as_array()).is_some());

        // 2. Al activar require_token=true en caliente, sin token debe responder 401
        require_token.store(true, Ordering::SeqCst);
        let unauth = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/artist?name=TV%20Girl")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 3. /api/artist con token devuelve perfil completo con canciones y avatar
        let first_bid = artists
            .first()
            .and_then(|a| a.get("browse_id"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let artist_uri = if !first_bid.is_empty() {
            format!("/api/artist?name=TV%20Girl&browseId={first_bid}&t=testtok99")
        } else {
            "/api/artist?name=TV%20Girl&t=testtok99".to_string()
        };
        let artist_resp = app
            .oneshot(
                axum::http::Request::builder()
                    .uri(&artist_uri)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(artist_resp.status(), StatusCode::OK);
        let artist_body = to_bytes(artist_resp.into_body(), 2 * 1024 * 1024).await.unwrap();
        let artist_json: Value = serde_json::from_slice(&artist_body).unwrap();
        assert_eq!(artist_json.get("not_found").and_then(|v| v.as_bool()), Some(false));
        let songs = artist_json
            .get("songs")
            .and_then(|v| v.as_array())
            .expect("artist songs array");
        assert!(!songs.is_empty(), "TV Girl artist profile must include songs");
    }
}
