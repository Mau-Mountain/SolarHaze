use crate::logger::DiagLogger;
use axum::{
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex as StdMutex, RwLock};
use std::time::Instant;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::net::TcpListener;
use tokio::sync::{watch, Mutex as TokioMutex};
use tower_http::cors::{Any, CorsLayer};

const MAX_BUFFER_FILE_BYTES: u64 = 36 * 1024 * 1024; // 36 MiB máx en RAM por pista (~35 min a 128 kbps)
const MAX_CACHED_STREAM_BUFFERS: usize = 2; // Máximo 2 pistas activas en buffer (~6-8 MiB RAM pico)

struct StreamBufferInner {
    data: Vec<u8>,
    total_len: Option<u64>,
    content_type: String,
    done: bool,
    failed: bool,
}

pub struct StreamBuffer {
    inner: StdMutex<StreamBufferInner>,
    progress_rx: watch::Receiver<usize>,
    last_used: StdMutex<Instant>,
}

impl StreamBuffer {
    fn touch(&self) {
        if let Ok(mut ts) = self.last_used.lock() {
            *ts = Instant::now();
        }
    }

    fn last_used_at(&self) -> Instant {
        self.last_used
            .lock()
            .map(|t| *t)
            .unwrap_or_else(|_| Instant::now())
    }
}

#[derive(Clone)]
pub struct RemoteStreamEntry {
    pub url: String,
    pub mime_type: Option<String>,
    pub created_at: Instant,
}

#[derive(Clone)]
pub struct ProxyState {
    pub covers_dir: PathBuf,
    pub client: Client,
    pub client_v4: Option<Client>,
    pub client_v6: Option<Client>,
    pub remote_tokens: Arc<RwLock<HashMap<String, RemoteStreamEntry>>>,
    pub stream_buffers: Arc<RwLock<HashMap<String, Arc<StreamBuffer>>>>,
    pub buffer_init_lock: Arc<TokioMutex<()>>,
    pub logger: Arc<RwLock<Option<Arc<DiagLogger>>>>,
}

#[derive(Deserialize)]
struct LocalQuery {
    p: String,
}

#[derive(Deserialize)]
struct ImgProxyQuery {
    url: String,
}

fn mime_for_ext(path: &std::path::Path) -> &'static str {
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

pub fn find_ffmpeg_binary() -> Option<PathBuf> {
    #[cfg(windows)]
    let bin_name = "ffmpeg.exe";
    #[cfg(not(windows))]
    let bin_name = "ffmpeg";

    if let Some(app_data) = dirs::data_dir() {
        let solar_bin = app_data.join("SolarHaze").join("bin").join(bin_name);
        if solar_bin.is_file() {
            return Some(solar_bin);
        }
    }

    #[cfg(unix)]
    {
        for std_path in ["/usr/bin/ffmpeg", "/usr/local/bin/ffmpeg"] {
            let p = PathBuf::from(std_path);
            if p.is_file() {
                return Some(p);
            }
        }
    }

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let cand = dir.join(bin_name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// Servidor HTTP Range local en Rust (0 ms para archivos locales/descargas + proxy keep-alive sin CORS para streams)
pub async fn start_local_audio_server(
    covers_dir: PathBuf,
    client: Client,
) -> Result<(u16, ProxyState), String> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    let client_v4 = Client::builder()
        .local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
        .pool_max_idle_per_host(8)
        .tcp_keepalive(Some(std::time::Duration::from_secs(30)))
        .build()
        .ok();
    let client_v6 = Client::builder()
        .local_address(IpAddr::V6(Ipv6Addr::UNSPECIFIED))
        .pool_max_idle_per_host(8)
        .tcp_keepalive(Some(std::time::Duration::from_secs(30)))
        .build()
        .ok();
    let state = ProxyState {
        covers_dir,
        client,
        client_v4,
        client_v6,
        remote_tokens: Arc::new(RwLock::new(HashMap::new())),
        stream_buffers: Arc::new(RwLock::new(HashMap::new())),
        buffer_init_lock: Arc::new(TokioMutex::new(())),
        logger: Arc::new(RwLock::new(None)),
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(serve_health))
        .route("/local", get(serve_local_file))
        .route("/local-compat", get(serve_local_compat_wav))
        .route("/cover/:name", get(serve_cover))
        .route("/img-proxy", get(serve_img_proxy))
        .route("/stream/:token", get(serve_remote_stream))
        .route("/stream-compat/:token", get(serve_compat_wav_stream))
        .layer(cors)
        .with_state(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("Audio server bind error: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();

    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    Ok((port, state))
}

impl ProxyState {
    pub fn set_logger(&self, logger: Arc<DiagLogger>) {
        if let Ok(mut g) = self.logger.write() {
            *g = Some(logger);
        }
    }

    fn log_warn(&self, msg: &str, details: Option<String>) {
        if let Ok(g) = self.logger.read() {
            if let Some(ref l) = *g {
                l.warn("proxy", msg, details);
            }
        }
    }

    /// Abre y valida la ÚNICA conexión upstream `bytes=0-` hacia el buffer progresivo en RAM.
    /// Si `googlevideo.com` rechaza con HTTP 403/5xx, devuelve `Err(status)` inmediatamente antes de
    /// entregar la URL al reproductor `<audio>` para que `YouTubeEngine` rote `visitorData` sin trabar la pista.
    pub async fn prime_remote_stream(
        &self,
        token: &str,
        url: &str,
        mime_type: Option<&str>,
    ) -> Result<(), u16> {
        // Si ya hay un buffer sano para este token, reutilizarlo (0 ms)
        if let Some(existing) = self
            .stream_buffers
            .read()
            .ok()
            .and_then(|m| m.get(token).cloned())
        {
            if existing.inner.lock().map(|g| !g.failed).unwrap_or(false) {
                existing.touch();
                return Ok(());
            }
        }
        let _guard = self.buffer_init_lock.lock().await;
        open_and_spawn_stream_buffer(self, token, url, mime_type)
            .await
            .map(|_| ())
    }

    pub fn register_remote_url(&self, token: &str, url: String) {
        self.register_remote_stream(token, url, None);
    }

    pub fn register_remote_stream(&self, token: &str, url: String, mime_type: Option<String>) {
        // Solo invalidar el buffer en RAM si la URL cambió (si es el mismo token ya pre-abierto por prime_remote_stream, conservarlo!)
        let url_changed = self
            .remote_tokens
            .read()
            .ok()
            .and_then(|m| m.get(token).map(|e| e.url != url))
            .unwrap_or(false);
        if url_changed {
            if let Ok(mut bufs) = self.stream_buffers.write() {
                bufs.remove(token);
            }
        }
        if let Ok(mut map) = self.remote_tokens.write() {
            if map.len() >= 240 && !map.contains_key(token) {
                if let Some(oldest_k) = map
                    .iter()
                    .min_by_key(|(_, entry)| entry.created_at)
                    .map(|(k, _)| k.clone())
                {
                    map.remove(&oldest_k);
                }
            }
            map.insert(
                token.to_string(),
                RemoteStreamEntry {
                    url,
                    mime_type,
                    created_at: Instant::now(),
                },
            );
        }
    }

    pub fn local_file_url(port: u16, file_path: &str) -> String {
        let encoded = URL_SAFE_NO_PAD.encode(file_path.as_bytes());
        format!("http://127.0.0.1:{port}/local?p={encoded}")
    }

    pub fn local_compat_url(port: u16, file_path: &str) -> Option<String> {
        find_ffmpeg_binary()?;
        let encoded = URL_SAFE_NO_PAD.encode(file_path.as_bytes());
        Some(format!("http://127.0.0.1:{port}/local-compat?p={encoded}"))
    }
}

async fn serve_health() -> impl IntoResponse {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(r#"{"ok":true,"service":"solarhaze-audio-proxy"}"#))
        .unwrap()
}

async fn serve_cover(
    State(state): State<ProxyState>,
    AxumPath(name): AxumPath<String>,
) -> impl IntoResponse {
    if name.contains("..") || name.contains('/') || name.contains('\\') {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let path = state.covers_dir.join(&name);
    match tokio::fs::read(&path).await {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime_for_ext(&path))
            .header(header::CACHE_CONTROL, "public, max-age=86400")
            .body(Body::from(bytes))
            .unwrap(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn serve_local_file(
    method: Method,
    Query(q): Query<LocalQuery>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let decoded = match URL_SAFE_NO_PAD.decode(q.p.as_bytes()) {
        Ok(b) => match String::from_utf8(b) {
            Ok(s) => s,
            Err(_) => return StatusCode::BAD_REQUEST.into_response(),
        },
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let path = PathBuf::from(&decoded);
    let meta = match tokio::fs::metadata(&path).await {
        Ok(m) if m.is_file() => m,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let total = meta.len();
    let mime = mime_for_ext(&path);

    if method == Method::HEAD {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, total)
            .body(Body::empty())
            .unwrap();
    }

    let mut file = match File::open(&path).await {
        Ok(f) => f,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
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

/// Proxy CORS ligero para que el extractor dinámico de colores (<canvas>) funcione en 100% de las portadas externas.
async fn serve_img_proxy(
    State(state): State<ProxyState>,
    Query(q): Query<ImgProxyQuery>,
) -> impl IntoResponse {
    let url = q.url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let resp = match state
        .client
        .get(url)
        .header(
            header::USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/134.0.0.0 Safari/537.36",
        )
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        _ => return StatusCode::BAD_GATEWAY.into_response(),
    };
    let ct = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();
    match resp.bytes().await {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, ct)
            .header(header::CACHE_CONTROL, "public, max-age=86400")
            .body(Body::from(bytes))
            .unwrap(),
        Err(_) => StatusCode::BAD_GATEWAY.into_response(),
    }
}

fn clean_audio_mime(raw: Option<&str>, fallback: Option<&str>) -> String {
    if let Some(r) = raw {
        let base = r.split(';').next().unwrap_or("").trim().to_lowercase();
        if base.starts_with("audio/") {
            return base;
        }
    }
    if let Some(fb) = fallback {
        let base = fb.split(';').next().unwrap_or("").trim().to_lowercase();
        if base.starts_with("audio/") {
            return base;
        }
    }
    "audio/webm".to_string()
}

fn upstream_user_agent_for_url(url: &str) -> &'static str {
    if url.contains("c=VISIONOS") || url.contains("c=IOS") {
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
    } else {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36"
    }
}

/// Acota peticiones open-ended `bytes=<start>-` a bloques de 1 MiB (206 Partial Content estándar).
/// Evita el heurístico 403 de `googlevideo.com` frente a descargas abiertas `bytes=0-` y reduce latencia inicial.
#[allow(dead_code)]
fn normalize_upstream_range(raw: Option<&str>) -> Option<String> {
    let r = raw?.trim();
    let spec = r.strip_prefix("bytes=")?;
    let (start_s, end_s) = spec.split_once('-')?;
    let start: u64 = start_s.trim().parse().ok()?;
    if end_s.trim().is_empty() {
        let end = start.saturating_add(1_048_575);
        Some(format!("bytes={start}-{end}"))
    } else {
        Some(r.to_string())
    }
}

/// Selecciona el cliente HTTP cuya familia IP (IPv4 vs IPv6) coincide exactamente con el parámetro `ip=`
/// firmado en la URL de googlevideo.com, evitando rechazos HTTP 403 en redes dual-stack.
fn pick_client_for_signed_url<'a>(state: &'a ProxyState, url: &str) -> &'a Client {
    if let Some(ip_param) = url.split("ip=").nth(1).and_then(|s| s.split('&').next()) {
        let is_v6 = ip_param.contains(':') || ip_param.contains("%3A") || ip_param.contains("%3a");
        if is_v6 {
            // Reutilizar el cliente compartido con YouTubeEngine conserva exactamente la misma IPv6 temporal de Windows
            return &state.client;
        } else if ip_param.contains('.') {
            if let Some(ref c4) = state.client_v4 {
                return c4;
            }
        }
    }
    &state.client
}

fn parse_http_range(raw: Option<&str>) -> Option<(u64, Option<u64>)> {
    let r = raw?.trim();
    let spec = r.strip_prefix("bytes=")?;
    let first_part = spec.split(',').next()?.trim();
    let (start_s, end_s) = first_part.split_once('-')?;
    let start: u64 = start_s.trim().parse().ok()?;
    let end = if end_s.trim().is_empty() {
        None
    } else {
        Some(end_s.trim().parse::<u64>().ok()?)
    };
    Some((start, end))
}

fn extract_total_len_from_headers(headers: &HeaderMap) -> Option<u64> {
    if let Some(cr) = headers
        .get(header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(total_str) = cr.split('/').nth(1) {
            if let Ok(n) = total_str.trim().parse::<u64>() {
                if n > 0 {
                    return Some(n);
                }
            }
        }
    }
    headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
}

fn serve_from_stream_buffer(
    buf: Arc<StreamBuffer>,
    method: Method,
    client_range: Option<&str>,
) -> Response {
    buf.touch();
    let (content_type, total_len) = {
        let Ok(g) = buf.inner.lock() else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        (g.content_type.clone(), g.total_len)
    };

    if method == Method::HEAD {
        let mut builder = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type)
            .header(header::ACCEPT_RANGES, "bytes");
        if let Some(total) = total_len {
            builder = builder.header(header::CONTENT_LENGTH, total);
        }
        return builder
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    let parsed_range = parse_http_range(client_range);
    let (start, end_inclusive, status, total_opt) = match (parsed_range, total_len) {
        (Some((req_start, req_end)), Some(total)) => {
            if req_start >= total {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{total}"))
                    .body(Body::empty())
                    .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
            }
            let end = req_end.unwrap_or(total - 1).min(total - 1);
            if req_start > end {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{total}"))
                    .body(Body::empty())
                    .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
            }
            (req_start, Some(end), StatusCode::PARTIAL_CONTENT, Some(total))
        }
        (Some((req_start, req_end)), None) => (req_start, req_end, StatusCode::PARTIAL_CONTENT, None),
        (None, Some(total)) => (0, Some(total - 1), StatusCode::OK, Some(total)),
        (None, None) => (0, None, StatusCode::OK, None),
    };

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCEPT_RANGES, "bytes");

    if let (Some(end), Some(total)) = (end_inclusive, total_opt) {
        let len = end - start + 1;
        builder = builder.header(header::CONTENT_LENGTH, len);
        if status == StatusCode::PARTIAL_CONTENT {
            builder = builder.header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{total}"),
            );
        }
    }

    let rx = buf.progress_rx.clone();
    let body_stream = futures_util::stream::unfold(
        (buf, rx, start as usize, end_inclusive.map(|e| e as usize)),
        |(buf, mut rx, mut cursor, end_opt)| async move {
            loop {
                if let Some(end_inc) = end_opt {
                    if cursor > end_inc {
                        return None;
                    }
                }
                enum Step {
                    Chunk(axum::body::Bytes),
                    Done,
                    Failed(&'static str),
                    Wait,
                }
                let step = {
                    match buf.inner.lock() {
                        Err(_) => Step::Failed("stream buffer poisoned"),
                        Ok(g) => {
                            if g.data.len() > cursor {
                                let avail_end = end_opt
                                    .map(|e| (e + 1).min(g.data.len()))
                                    .unwrap_or(g.data.len());
                                let chunk_end = (cursor + 64 * 1024).min(avail_end);
                                let bytes =
                                    axum::body::Bytes::copy_from_slice(&g.data[cursor..chunk_end]);
                                cursor = chunk_end;
                                Step::Chunk(bytes)
                            } else if g.done {
                                Step::Done
                            } else if g.failed {
                                Step::Failed("upstream stream aborted")
                            } else {
                                Step::Wait
                            }
                        }
                    }
                };
                match step {
                    Step::Chunk(bytes) => return Some((Ok(bytes), (buf, rx, cursor, end_opt))),
                    Step::Done => return None,
                    Step::Failed(msg) => {
                        return Some((Err(std::io::Error::other(msg)), (buf, rx, cursor, end_opt)));
                    }
                    Step::Wait => {}
                }
                if rx.changed().await.is_err() {
                    // Sender cerrado: revisar última vez si quedan bytes o terminó
                    let final_chunk = {
                        let Ok(g) = buf.inner.lock() else {
                            return None;
                        };
                        if g.data.len() > cursor {
                            let avail_end = end_opt
                                .map(|e| (e + 1).min(g.data.len()))
                                .unwrap_or(g.data.len());
                            let bytes =
                                axum::body::Bytes::copy_from_slice(&g.data[cursor..avail_end]);
                            cursor = avail_end;
                            Some(Ok(bytes))
                        } else {
                            None
                        }
                    };
                    return final_chunk.map(|item| (item, (buf, rx, cursor, end_opt)));
                }
            }
        },
    );

    builder
        .body(Body::from_stream(body_stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// Abre la conexión upstream `bytes=0-` y arranca la tarea en segundo plano que drena el tema al buffer RAM.
/// Debe llamarse bajo `state.buffer_init_lock`.
async fn open_and_spawn_stream_buffer(
    state: &ProxyState,
    token: &str,
    url: &str,
    expected_mime: Option<&str>,
) -> Result<Option<Arc<StreamBuffer>>, u16> {
    let ua = upstream_user_agent_for_url(url);
    let is_vision_or_ios = url.contains("c=VISIONOS") || url.contains("c=IOS");
    let upstream_client = pick_client_for_signed_url(state, url);

    let build_req = |with_origin: bool, with_range: bool| {
        let mut r = upstream_client.get(url).header(header::USER_AGENT, ua);
        if with_range {
            r = r.header(header::RANGE, "bytes=0-");
        }
        if with_origin {
            r = r
                .header(header::ORIGIN, "https://www.youtube.com")
                .header(header::REFERER, "https://www.youtube.com/");
        }
        r
    };

    let mut upstream = match build_req(!is_vision_or_ios, true).send().await {
        Ok(r) => r,
        Err(e) => {
            state.log_warn(
                "Error de red al conectar proxy con stream remoto",
                Some(format!("token={token} err={e}")),
            );
            return Err(StatusCode::BAD_GATEWAY.as_u16());
        }
    };

    if upstream.status() == StatusCode::FORBIDDEN {
        if let Ok(retry_resp) = build_req(is_vision_or_ios, false).send().await {
            if retry_resp.status().is_success() || retry_resp.status() == StatusCode::PARTIAL_CONTENT {
                upstream = retry_resp;
            }
        }
    }

    let status = upstream.status();
    if !(status.is_success() || status == StatusCode::PARTIAL_CONTENT) {
        let remote_ip = upstream
            .remote_addr()
            .map(|a| a.to_string())
            .unwrap_or_else(|| "unknown".into());
        let signed_ip = url
            .split("ip=")
            .nth(1)
            .and_then(|s| s.split('&').next())
            .unwrap_or("unknown");
        state.log_warn(
            &format!("Upstream devolvió HTTP {} para stream", status.as_u16()),
            Some(format!(
                "token={token} expected_mime={} remote={} signed_ip={}",
                expected_mime.unwrap_or("unknown"),
                remote_ip,
                signed_ip
            )),
        );
        return Err(status.as_u16());
    }

    let up_ct = upstream
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let resolved_ct = clean_audio_mime(up_ct.as_deref(), expected_mime);
    let total_len = extract_total_len_from_headers(upstream.headers());

    if total_len.map(|n| n > MAX_BUFFER_FILE_BYTES).unwrap_or(false) {
        return Ok(None);
    }

    let (tx, rx) = watch::channel(0usize);
    let prealloc = total_len.unwrap_or(0).min(8 * 1024 * 1024) as usize;
    let buf = Arc::new(StreamBuffer {
        inner: StdMutex::new(StreamBufferInner {
            data: Vec::with_capacity(prealloc),
            total_len,
            content_type: resolved_ct,
            done: false,
            failed: false,
        }),
        progress_rx: rx,
        last_used: StdMutex::new(Instant::now()),
    });

    if let Ok(mut bufs) = state.stream_buffers.write() {
        while bufs.len() >= MAX_CACHED_STREAM_BUFFERS {
            if let Some(oldest_k) = bufs
                .iter()
                .min_by_key(|(_, b)| b.last_used_at())
                .map(|(k, _)| k.clone())
            {
                bufs.remove(&oldest_k);
            } else {
                break;
            }
        }
        bufs.insert(token.to_string(), buf.clone());
    }

    let bg_buf = buf.clone();
    tokio::spawn(async move {
        use futures_util::StreamExt;
        let mut stream = upstream.bytes_stream();
        let mut had_error = false;
        while let Some(item) = stream.next().await {
            match item {
                Ok(chunk) if !chunk.is_empty() => {
                    let new_len = {
                        let Ok(mut g) = bg_buf.inner.lock() else {
                            break;
                        };
                        if (g.data.len() as u64) + (chunk.len() as u64) > MAX_BUFFER_FILE_BYTES {
                            g.done = true;
                            let _ = tx.send(g.data.len());
                            return;
                        }
                        g.data.extend_from_slice(&chunk);
                        g.data.len()
                    };
                    let _ = tx.send(new_len);
                }
                Ok(_) => {}
                Err(_) => {
                    had_error = true;
                    break;
                }
            }
        }
        let final_len = {
            let Ok(mut g) = bg_buf.inner.lock() else {
                return;
            };
            let actual = g.data.len() as u64;
            if had_error && g.total_len.map(|t| actual < t).unwrap_or(true) {
                g.failed = true;
            } else {
                if g.total_len.is_none() && actual > 0 {
                    g.total_len = Some(actual);
                }
                g.done = true;
            }
            g.data.len()
        };
        let _ = tx.send(final_len);
    });

    Ok(Some(buf))
}

async fn serve_remote_stream(
    method: Method,
    State(state): State<ProxyState>,
    AxumPath(token): AxumPath<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let client_range = headers.get(header::RANGE).and_then(|v| v.to_str().ok());

    // 1) Camino ultrarrápido (<0.05 ms): servir bloques Range / seeks desde el buffer progresivo en RAM
    // sin volver a abrir conexiones HTTP contra googlevideo.com (elimina HTTP 403 en bytes=1048576-).
    if let Some(existing_buf) = state
        .stream_buffers
        .read()
        .ok()
        .and_then(|m| m.get(&token).cloned())
    {
        let usable = existing_buf
            .inner
            .lock()
            .map(|g| !g.failed || g.data.len() > parse_http_range(client_range).map(|(s, _)| s as usize).unwrap_or(0))
            .unwrap_or(false);
        if usable {
            return serve_from_stream_buffer(existing_buf, method, client_range);
        }
    }

    let entry = {
        let map = match state.remote_tokens.read() {
            Ok(m) => m,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        match map.get(&token) {
            Some(e) => e.clone(),
            None => return StatusCode::NOT_FOUND.into_response(),
        }
    };

    let ua = upstream_user_agent_for_url(&entry.url);
    let is_vision_or_ios = entry.url.contains("c=VISIONOS") || entry.url.contains("c=IOS");
    let upstream_client = pick_client_for_signed_url(&state, &entry.url);

    // HEAD ligero si todavía no existe buffer para este token (WebKitGTK / GStreamer souphttpsrc)
    if method == Method::HEAD {
        let mut req = upstream_client
            .get(&entry.url)
            .header(header::USER_AGENT, ua)
            .header(header::RANGE, "bytes=0-0");
        if !is_vision_or_ios {
            req = req
                .header(header::ORIGIN, "https://www.youtube.com")
                .header(header::REFERER, "https://www.youtube.com/");
        }
        let upstream = match req.send().await {
            Ok(r) => r,
            Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
        };
        let status = upstream.status();
        if !(status.is_success() || status == StatusCode::PARTIAL_CONTENT) {
            return Response::builder()
                .status(status)
                .header(header::CACHE_CONTROL, "no-store")
                .body(Body::empty())
                .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response());
        }
        let up_ct = upstream
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let resolved_ct = clean_audio_mime(up_ct.as_deref(), entry.mime_type.as_deref());
        let mut builder = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, resolved_ct)
            .header(header::ACCEPT_RANGES, "bytes");
        if let Some(total) = extract_total_len_from_headers(upstream.headers()) {
            builder = builder.header(header::CONTENT_LENGTH, total);
        }
        return builder
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }

    // 2) Serializar la apertura inicial para que dos peticiones simultáneas compartan UNA conexión `bytes=0-`.
    let _init_guard = state.buffer_init_lock.lock().await;
    if let Some(existing_buf) = state
        .stream_buffers
        .read()
        .ok()
        .and_then(|m| m.get(&token).cloned())
    {
        let usable = existing_buf
            .inner
            .lock()
            .map(|g| !g.failed)
            .unwrap_or(false);
        if usable {
            drop(_init_guard);
            return serve_from_stream_buffer(existing_buf, method, client_range);
        }
    }

    match open_and_spawn_stream_buffer(&state, &token, &entry.url, entry.mime_type.as_deref()).await {
        Ok(Some(buf)) => {
            drop(_init_guard);
            serve_from_stream_buffer(buf, method, client_range)
        }
        Ok(None) => {
            // Audio muy largo (>36 MiB): passthrough directo
            drop(_init_guard);
            let mut req = upstream_client.get(&entry.url).header(header::USER_AGENT, ua);
            if !is_vision_or_ios {
                req = req
                    .header(header::ORIGIN, "https://www.youtube.com")
                    .header(header::REFERER, "https://www.youtube.com/");
            }
            if let Some(rs) = client_range {
                req = req.header(header::RANGE, rs);
            }
            match req.send().await {
                Ok(up) if up.status().is_success() || up.status() == StatusCode::PARTIAL_CONTENT => {
                    let up_ct = up
                        .headers()
                        .get(header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.to_string());
                    let resolved_ct = clean_audio_mime(up_ct.as_deref(), entry.mime_type.as_deref());
                    let mut builder = Response::builder()
                        .status(up.status())
                        .header(header::CONTENT_TYPE, resolved_ct)
                        .header(header::ACCEPT_RANGES, "bytes");
                    for h in [header::CONTENT_LENGTH, header::CONTENT_RANGE] {
                        if let Some(v) = up.headers().get(&h) {
                            builder = builder.header(h, v.clone());
                        }
                    }
                    builder
                        .body(Body::from_stream(up.bytes_stream()))
                        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
                }
                Ok(up) => Response::builder()
                    .status(up.status())
                    .header(header::CACHE_CONTROL, "no-store")
                    .body(Body::empty())
                    .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response()),
                Err(_) => StatusCode::BAD_GATEWAY.into_response(),
            }
        }
        Err(code) => Response::builder()
            .status(StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY))
            .header(header::CACHE_CONTROL, "no-store")
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response()),
    }
}

async fn spawn_ffmpeg_wav_response(
    state: &ProxyState,
    ffmpeg: PathBuf,
    input: &str,
    is_remote_http: bool,
    label: &str,
) -> Response {
    let mut cmd = tokio::process::Command::new(ffmpeg);
    cmd.args(["-nostdin", "-loglevel", "error"]);
    if is_remote_http {
        let ua = upstream_user_agent_for_url(input);
        cmd.args([
            "-reconnect",
            "1",
            "-reconnect_streamed",
            "1",
            "-reconnect_delay_max",
            "2",
            "-user_agent",
            ua,
            "-headers",
            "Origin: https://www.youtube.com\r\nReferer: https://www.youtube.com/\r\n",
        ]);
    }
    cmd.args([
        "-i",
        input,
        "-vn",
        "-ac",
        "2",
        "-ar",
        "44100",
        "-c:a",
        "pcm_s16le",
        "-f",
        "wav",
        "pipe:1",
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);

    #[cfg(windows)]
    {
        cmd.creation_flags(0x08000000);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            state.log_warn(
                "No se pudo lanzar ffmpeg compatibilidad WAV",
                Some(format!("{label}: {e}")),
            );
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    let Some(mut stdout) = child.stdout.take() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let stderr_opt = child.stderr.take();

    // Esperar el primer bloque WAV real antes de responder 200 OK (evita enviar 200 OK vacío si upstream falla)
    let mut first_buf = vec![0u8; 16 * 1024];
    let first_read = tokio::time::timeout(
        std::time::Duration::from_secs(8),
        stdout.read(&mut first_buf),
    )
    .await;

    let first_chunk = match first_read {
        Ok(Ok(n)) if n > 0 => {
            first_buf.truncate(n);
            axum::body::Bytes::from(first_buf)
        }
        other => {
            let mut err_txt = String::new();
            if let Some(mut se) = stderr_opt {
                let mut tmp = vec![0u8; 1024];
                if let Ok(Ok(k)) = tokio::time::timeout(
                    std::time::Duration::from_millis(400),
                    se.read(&mut tmp),
                )
                .await
                {
                    err_txt = String::from_utf8_lossy(&tmp[..k]).trim().to_string();
                }
            }
            let reason = match other {
                Ok(Ok(0)) => "ffmpeg terminó sin datos de audio".to_string(),
                Ok(Err(e)) => format!("error leyendo stdout ffmpeg: {e}"),
                Err(_) => "timeout esperando audio WAV de ffmpeg".to_string(),
                Ok(Ok(_)) => String::new(),
            };
            state.log_warn(
                "Fallo transcodificación compatibilidad WAV (ffmpeg)",
                Some(format!(
                    "{label} | {reason}{}",
                    if err_txt.is_empty() {
                        String::new()
                    } else {
                        format!(" | stderr={err_txt}")
                    }
                )),
            );
            let _ = child.kill().await;
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    // Mantener vivo el Child handle mientras dure el stream; al cerrarse la conexión, kill_on_drop lo termina
    let reader_stream = tokio_util::io::ReaderStream::with_capacity(stdout, 32 * 1024);
    let guarded = futures_util::stream::unfold(
        (Some(first_chunk), reader_stream, child),
        |(first_opt, mut rs, ch)| async move {
            use futures_util::StreamExt;
            if let Some(first) = first_opt {
                return Some((Ok::<axum::body::Bytes, std::io::Error>(first), (None, rs, ch)));
            }
            match rs.next().await {
                Some(item) => Some((item, (None, rs, ch))),
                None => None,
            }
        },
    );

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "audio/wav")
        .header(header::ACCEPT_RANGES, "none")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from_stream(guarded))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// Respaldo universal PCM WAV vía ffmpeg local para archivos locales (.m4a/AAC) en Linux sin gstreamer1.0-libav.
async fn serve_local_compat_wav(
    method: Method,
    State(state): State<ProxyState>,
    Query(q): Query<LocalQuery>,
) -> impl IntoResponse {
    let decoded = match URL_SAFE_NO_PAD.decode(q.p.as_bytes()) {
        Ok(b) => match String::from_utf8(b) {
            Ok(s) => s,
            Err(_) => return StatusCode::BAD_REQUEST.into_response(),
        },
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let path = PathBuf::from(&decoded);
    match tokio::fs::metadata(&path).await {
        Ok(m) if m.is_file() => {}
        _ => return StatusCode::NOT_FOUND.into_response(),
    }
    let Some(ffmpeg) = find_ffmpeg_binary() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if method == Method::HEAD {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "audio/wav")
            .header(header::ACCEPT_RANGES, "none")
            .header(header::CACHE_CONTROL, "no-store")
            .body(Body::empty())
            .unwrap();
    }
    spawn_ffmpeg_wav_response(&state, ffmpeg, &decoded, false, "local-compat").await
}

/// Respaldo universal PCM WAV vía ffmpeg local para sistemas Linux sin plugins GStreamer AAC/Opus.
/// Solo se invoca si WebKitGTK rechaza tanto Opus/WebM como AAC/MP4 con NotSupportedError.
async fn serve_compat_wav_stream(
    method: Method,
    State(state): State<ProxyState>,
    AxumPath(token): AxumPath<String>,
) -> impl IntoResponse {
    let entry = {
        let map = match state.remote_tokens.read() {
            Ok(m) => m,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        match map.get(&token) {
            Some(e) => e.clone(),
            None => return StatusCode::NOT_FOUND.into_response(),
        }
    };

    let Some(ffmpeg) = find_ffmpeg_binary() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };

    if method == Method::HEAD {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "audio/wav")
            .header(header::ACCEPT_RANGES, "none")
            .header(header::CACHE_CONTROL, "no-store")
            .body(Body::empty())
            .unwrap();
    }

    spawn_ffmpeg_wav_response(&state, ffmpeg, &entry.url, true, &format!("token={token}")).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compat_wav_endpoint_with_local_file_and_bad_upstream() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let client = Client::builder().no_proxy().build().unwrap();
            let (port, state) = start_local_audio_server(std::env::temp_dir(), client.clone())
                .await
                .expect("start proxy");

            // 1. /health
            let h = client
                .get(format!("http://127.0.0.1:{port}/health"))
                .send()
                .await
                .expect("health");
            assert!(h.status().is_success());

            // 2. Unknown token -> 404
            let nf = client
                .get(format!("http://127.0.0.1:{port}/stream-compat/does_not_exist"))
                .send()
                .await
                .expect("404");
            assert_eq!(nf.status(), StatusCode::NOT_FOUND);

            // 3. If ffmpeg is installed, verify real WAV RIFF header streaming and HEAD Accept-Ranges: none
            if let Some(ffmpeg) = find_ffmpeg_binary() {
                let sample_path = std::env::temp_dir().join("solarhaze_proxy_compat_test.wav");
                let gen = tokio::process::Command::new(&ffmpeg)
                    .args([
                        "-y",
                        "-f",
                        "lavfi",
                        "-i",
                        "sine=frequency=440:duration=0.4",
                        "-ar",
                        "44100",
                        "-ac",
                        "2",
                        sample_path.to_str().unwrap(),
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .await
                    .expect("gen wav");
                assert!(gen.success());

                let compat_url = ProxyState::local_compat_url(port, sample_path.to_str().unwrap())
                    .expect("local_compat_url");

                let head = client.head(&compat_url).send().await.expect("HEAD compat");
                assert_eq!(head.status(), StatusCode::OK);
                assert_eq!(
                    head.headers().get("content-type").and_then(|v| v.to_str().ok()),
                    Some("audio/wav")
                );
                assert_eq!(
                    head.headers().get("accept-ranges").and_then(|v| v.to_str().ok()),
                    Some("none")
                );

                let get_resp = client.get(&compat_url).send().await.expect("GET compat");
                assert_eq!(get_resp.status(), StatusCode::OK);
                assert_eq!(
                    get_resp.headers().get("accept-ranges").and_then(|v| v.to_str().ok()),
                    Some("none")
                );
                let body = get_resp.bytes().await.expect("wav bytes");
                assert!(body.len() > 1000, "WAV stream too small: {}", body.len());
                assert_eq!(&body[0..4], b"RIFF", "Missing RIFF header");
                assert_eq!(&body[8..12], b"WAVE", "Missing WAVE signature");

                // 4. Unreachable remote URL in /stream-compat/:token should return 502 Bad Gateway (NOT empty 200 OK!)
                state.register_remote_stream(
                    "bad_token",
                    format!("http://127.0.0.1:{port}/stream/nonexistent"),
                    Some("audio/webm".into()),
                );
                let bad_resp = client
                    .get(format!("http://127.0.0.1:{port}/stream-compat/bad_token"))
                    .send()
                    .await
                    .expect("bad compat");
                assert_eq!(
                    bad_resp.status(),
                    StatusCode::BAD_GATEWAY,
                    "Broken ffmpeg upstream must return 502, not empty 200"
                );

                let _ = std::fs::remove_file(&sample_path);
            }
        });
    }

    #[test]
    fn test_upstream_ua_and_bounded_range_normalization() {
        assert!(upstream_user_agent_for_url("https://rr1---sn.googlevideo.com/videoplayback?c=VISIONOS&itag=140").contains("Safari/605.1.15"));
        assert!(upstream_user_agent_for_url("https://rr1---sn.googlevideo.com/videoplayback?c=WEB&itag=251").contains("Chrome/134"));
        assert_eq!(
            normalize_upstream_range(Some("bytes=0-")).as_deref(),
            Some("bytes=0-1048575")
        );
        assert_eq!(
            normalize_upstream_range(Some("bytes=1048576-")).as_deref(),
            Some("bytes=1048576-2097151")
        );
        assert_eq!(
            normalize_upstream_range(Some("bytes=0-65535")).as_deref(),
            Some("bytes=0-65535")
        );
        assert_eq!(normalize_upstream_range(None), None);
    }
}
