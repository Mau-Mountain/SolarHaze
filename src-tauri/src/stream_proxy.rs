use axum::{
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Instant;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct ProxyState {
    pub covers_dir: PathBuf,
    pub client: Client,
    pub remote_tokens: Arc<RwLock<HashMap<String, (String, Instant)>>>,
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

/// Servidor HTTP Range local en Rust (0 ms para archivos locales/descargas + proxy keep-alive sin CORS para streams)
pub async fn start_local_audio_server(covers_dir: PathBuf, client: Client) -> Result<(u16, ProxyState), String> {
    let state = ProxyState {
        covers_dir,
        client,
        remote_tokens: Arc::new(RwLock::new(HashMap::new())),
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/local", get(serve_local_file))
        .route("/cover/:name", get(serve_cover))
        .route("/img-proxy", get(serve_img_proxy))
        .route("/stream/:token", get(serve_remote_stream))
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
    pub fn register_remote_url(&self, token: &str, url: String) {
        if let Ok(mut map) = self.remote_tokens.write() {
            if map.len() >= 160 && !map.contains_key(token) {
                if let Some(oldest_k) = map
                    .iter()
                    .min_by_key(|(_, (_, ts))| *ts)
                    .map(|(k, _)| k.clone())
                {
                    map.remove(&oldest_k);
                }
            }
            map.insert(token.to_string(), (url, Instant::now()));
        }
    }

    pub fn local_file_url(port: u16, file_path: &str) -> String {
        let encoded = URL_SAFE_NO_PAD.encode(file_path.as_bytes());
        format!("http://127.0.0.1:{port}/local?p={encoded}")
    }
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

async fn serve_local_file(Query(q): Query<LocalQuery>, headers: HeaderMap) -> impl IntoResponse {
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

async fn serve_remote_stream(
    State(state): State<ProxyState>,
    AxumPath(token): AxumPath<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let target_url = {
        let map = match state.remote_tokens.read() {
            Ok(m) => m,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        match map.get(&token) {
            Some((u, _)) => u.clone(),
            None => return StatusCode::NOT_FOUND.into_response(),
        }
    };

    let mut req = state
        .client
        .get(&target_url)
        .header(
            header::USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36",
        );

    if let Some(range) = headers.get(header::RANGE) {
        req = req.header(header::RANGE, range.clone());
    }

    let upstream = match req.send().await {
        Ok(r) => r,
        Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
    };

    let status = upstream.status();
    let mut builder = Response::builder().status(status);
    let mut has_accept_ranges = false;
    for h in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
    ] {
        if let Some(v) = upstream.headers().get(&h) {
            if h == header::ACCEPT_RANGES {
                has_accept_ranges = true;
            }
            builder = builder.header(h, v.clone());
        }
    }
    if !has_accept_ranges {
        builder = builder.header(header::ACCEPT_RANGES, "bytes");
    }
    builder
        .body(Body::from_stream(upstream.bytes_stream()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}
