//! Motor nativo de Discord Rich Presence (IPC local sin dependencias externas)
//! Replica el comportamiento de Spotify en Discord:
//! - Tipo 2 ("Escuchando"), barra de progreso en vivo (start/end), portada HD pública
//! - Anti-parpadeo al cambiar canción o buscar en la barra de progreso
//! - Limpieza automática al pausar (configurable) y al cerrar SolarHaze
//! - Reconexión silenciosa automática si Discord se abre o reinicia después

use crate::db::{normalize_key, Database};
use crate::logger::DiagLogger;
use crate::models::{DiscordPlaybackPayload, DiscordRpcConfig, DiscordRpcStatus, Track};
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, oneshot};

pub const DEFAULT_DISCORD_CLIENT_ID: &str = "1583564335987564614";

const KEY_ENABLED: &str = "discord_rpc_enabled";
const KEY_CLIENT_ID: &str = "discord_rpc_client_id";
const KEY_DISPLAY_MODE: &str = "discord_rpc_display_mode";
const KEY_HIDE_PAUSED: &str = "discord_rpc_hide_when_paused";
const KEY_SHOW_BUTTONS: &str = "discord_rpc_show_buttons";

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

enum RpcCommand {
    UpdatePlayback(DiscordPlaybackPayload),
    UpdateConfig(DiscordRpcConfig),
    Reconnect,
    Shutdown(oneshot::Sender<()>),
}

#[derive(Clone)]
struct SentSignature {
    track_id: String,
    is_playing: bool,
    paused_shown: bool,
    start_epoch: Option<i64>,
    end_epoch: Option<i64>,
    display_mode: String,
    show_buttons: bool,
    cover_url: Option<String>,
    music_url: Option<String>,
}

pub struct DiscordRpcController {
    tx: mpsc::UnboundedSender<RpcCommand>,
    status: Arc<RwLock<DiscordRpcStatus>>,
    db: Arc<Database>,
}

impl DiscordRpcController {
    pub fn new(db: Arc<Database>, client: Client, logger: Arc<DiagLogger>) -> Self {
        let initial_cfg = load_config(&db);
        let initial_status = DiscordRpcStatus {
            enabled: initial_cfg.enabled,
            connected: false,
            discord_username: None,
            client_id: initial_cfg.client_id.clone(),
            display_mode: initial_cfg.display_mode.clone(),
            hide_when_paused: initial_cfg.hide_when_paused,
            show_buttons: initial_cfg.show_buttons,
            is_showing_presence: false,
            active_title: None,
            active_artist: None,
            active_album: None,
            active_cover: None,
            active_music_url: None,
            last_error: None,
        };

        let status = Arc::new(RwLock::new(initial_status));
        let (tx, rx) = mpsc::unbounded_channel();

        let status_bg = status.clone();
        let db_bg = db.clone();
        std::thread::spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(r) => r,
                Err(_) => return,
            };
            rt.block_on(worker_loop(rx, initial_cfg, status_bg, db_bg, client, logger));
        });

        Self { tx, status, db }
    }

    pub fn get_status(&self) -> DiscordRpcStatus {
        self.status.read().map(|s| s.clone()).unwrap_or_else(|_| {
            let cfg = load_config(&self.db);
            DiscordRpcStatus {
                enabled: cfg.enabled,
                connected: false,
                discord_username: None,
                client_id: cfg.client_id,
                display_mode: cfg.display_mode,
                hide_when_paused: cfg.hide_when_paused,
                show_buttons: cfg.show_buttons,
                is_showing_presence: false,
                active_title: None,
                active_artist: None,
                active_album: None,
                active_cover: None,
                active_music_url: None,
                last_error: None,
            }
        })
    }

    pub fn update_config(&self, mut cfg: DiscordRpcConfig) -> DiscordRpcStatus {
        cfg.client_id = sanitize_client_id(&cfg.client_id);
        cfg.display_mode = sanitize_display_mode(&cfg.display_mode);
        save_config(&self.db, &cfg);

        if let Ok(mut st) = self.status.write() {
            st.enabled = cfg.enabled;
            st.client_id = cfg.client_id.clone();
            st.display_mode = cfg.display_mode.clone();
            st.hide_when_paused = cfg.hide_when_paused;
            st.show_buttons = cfg.show_buttons;
            if !cfg.enabled {
                st.connected = false;
                st.discord_username = None;
                st.is_showing_presence = false;
                st.last_error = None;
            }
        }

        let _ = self.tx.send(RpcCommand::UpdateConfig(cfg));
        self.get_status()
    }

    pub fn update_playback(&self, payload: DiscordPlaybackPayload) {
        let _ = self.tx.send(RpcCommand::UpdatePlayback(payload));
    }

    pub fn clear_presence(&self) {
        let _ = self.tx.send(RpcCommand::UpdatePlayback(DiscordPlaybackPayload {
            track: None,
            is_playing: false,
            is_loading: false,
            current_time: 0.0,
            duration: 0.0,
            resolved_video_id: None,
            music_url: None,
        }));
    }

    pub fn reconnect(&self) {
        let _ = self.tx.send(RpcCommand::Reconnect);
    }

    pub fn shutdown_blocking(&self) {
        let (done_tx, mut done_rx) = oneshot::channel();
        if self.tx.send(RpcCommand::Shutdown(done_tx)).is_ok() {
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(650) {
                match done_rx.try_recv() {
                    Ok(()) => break,
                    Err(oneshot::error::TryRecvError::Closed) => break,
                    Err(oneshot::error::TryRecvError::Empty) => {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
            }
        }
    }
}

fn sanitize_client_id(raw: &str) -> String {
    let digits: String = raw.trim().chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 16 && digits.len() <= 22 {
        digits
    } else {
        DEFAULT_DISCORD_CLIENT_ID.to_string()
    }
}

fn sanitize_display_mode(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "artist" => "artist".into(),
        "song" => "song".into(),
        _ => "app".into(),
    }
}

fn load_config(db: &Database) -> DiscordRpcConfig {
    let enabled = db
        .get_setting(KEY_ENABLED)
        .map(|v| v != "0")
        .unwrap_or(true);
    let client_id = db
        .get_setting(KEY_CLIENT_ID)
        .map(|v| sanitize_client_id(&v))
        .unwrap_or_else(|| DEFAULT_DISCORD_CLIENT_ID.to_string());
    let display_mode = db
        .get_setting(KEY_DISPLAY_MODE)
        .map(|v| sanitize_display_mode(&v))
        .unwrap_or_else(|| "app".to_string());
    let hide_when_paused = db
        .get_setting(KEY_HIDE_PAUSED)
        .map(|v| v != "0")
        .unwrap_or(true);
    let show_buttons = db
        .get_setting(KEY_SHOW_BUTTONS)
        .map(|v| v != "0")
        .unwrap_or(true);

    DiscordRpcConfig {
        enabled,
        client_id,
        display_mode,
        hide_when_paused,
        show_buttons,
    }
}

fn save_config(db: &Database, cfg: &DiscordRpcConfig) {
    let _ = db.set_setting(KEY_ENABLED, if cfg.enabled { "1" } else { "0" });
    let _ = db.set_setting(KEY_CLIENT_ID, &cfg.client_id);
    let _ = db.set_setting(KEY_DISPLAY_MODE, &cfg.display_mode);
    let _ = db.set_setting(KEY_HIDE_PAUSED, if cfg.hide_when_paused { "1" } else { "0" });
    let _ = db.set_setting(KEY_SHOW_BUTTONS, if cfg.show_buttons { "1" } else { "0" });
}

// ============================================================================
// Capa de transporte nativa multiplataforma:
// - Windows: Named Pipe (\\.\pipe\discord-ipc-0..9)
// - Linux / macOS: Unix Domain Socket ($XDG_RUNTIME_DIR, Flatpak, Snap, /tmp)
// ============================================================================

#[cfg(any(windows, unix))]
enum ConnectPathErr {
    NotFound,
    Transient(String),
    Fatal(String),
}

#[cfg(windows)]
type PipeStream = tokio::net::windows::named_pipe::NamedPipeClient;

#[cfg(unix)]
type PipeStream = tokio::net::UnixStream;

#[cfg(any(windows, unix))]
struct DiscordIpcConnection {
    pipe: PipeStream,
    nonce_seq: u64,
    username: Option<String>,
    supports_status_display_type: bool,
    supports_buttons: bool,
}

#[cfg(any(windows, unix))]
impl DiscordIpcConnection {
    #[cfg(windows)]
    async fn connect(client_id: &str) -> Result<Self, String> {
        let mut last_err = String::from("Discord no está abierto en este equipo");
        for idx in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{idx}");
            match Self::connect_path(&path, client_id).await {
                Ok(conn) => return Ok(conn),
                Err(ConnectPathErr::NotFound) => continue,
                Err(ConnectPathErr::Fatal(e)) => return Err(e),
                Err(ConnectPathErr::Transient(e)) => {
                    last_err = format!("Pipe {idx}: {e}");
                }
            }
        }
        Err(last_err)
    }

    #[cfg(unix)]
    async fn connect(client_id: &str) -> Result<Self, String> {
        let mut last_err = String::from("Discord no está abierto en este equipo");
        let mut dirs_to_check: Vec<std::path::PathBuf> = Vec::new();
        for env_key in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
            if let Ok(val) = std::env::var(env_key) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    let base = std::path::PathBuf::from(trimmed);
                    dirs_to_check.push(base.clone());
                    // Rutas oficiales de Discord Flatpak, Vesktop Flatpak y Snap en Linux Mint / Ubuntu
                    dirs_to_check.push(base.join("app").join("com.discordapp.Discord"));
                    dirs_to_check.push(base.join("app").join("dev.vencord.Vesktop"));
                    dirs_to_check.push(base.join("snap.discord"));
                }
            }
        }
        dirs_to_check.push(std::path::PathBuf::from("/tmp"));

        for dir in dirs_to_check {
            if !dir.exists() {
                continue;
            }
            for idx in 0..10 {
                let path = dir.join(format!("discord-ipc-{idx}"));
                if !path.exists() {
                    continue;
                }
                let path_str = path.to_string_lossy();
                match Self::connect_path(&path_str, client_id).await {
                    Ok(conn) => return Ok(conn),
                    Err(ConnectPathErr::NotFound) => continue,
                    Err(ConnectPathErr::Fatal(e)) => return Err(e),
                    Err(ConnectPathErr::Transient(e)) => {
                        last_err = format!("Socket {idx}: {e}");
                    }
                }
            }
        }
        Err(last_err)
    }

    #[cfg(windows)]
    async fn open_ipc_stream(path: &str) -> Result<PipeStream, ConnectPathErr> {
        use tokio::net::windows::named_pipe::ClientOptions;

        for attempt in 0..3 {
            match ClientOptions::new().open(path) {
                Ok(p) => return Ok(p),
                Err(e) => {
                    let code = e.raw_os_error();
                    if code == Some(231) && attempt < 2 {
                        tokio::time::sleep(Duration::from_millis(60)).await;
                        continue;
                    }
                    if code == Some(2) {
                        return Err(ConnectPathErr::NotFound);
                    }
                    return Err(ConnectPathErr::Transient(e.to_string()));
                }
            }
        }
        Err(ConnectPathErr::NotFound)
    }

    #[cfg(unix)]
    async fn open_ipc_stream(path: &str) -> Result<PipeStream, ConnectPathErr> {
        match tokio::net::UnixStream::connect(path).await {
            Ok(s) => Ok(s),
            Err(e) => {
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                ) {
                    Err(ConnectPathErr::NotFound)
                } else {
                    Err(ConnectPathErr::Transient(e.to_string()))
                }
            }
        }
    }

    async fn connect_path(path: &str, client_id: &str) -> Result<Self, ConnectPathErr> {
        let pipe = Self::open_ipc_stream(path).await?;

        let mut conn = Self {
            pipe,
            nonce_seq: 0,
            username: None,
            supports_status_display_type: true,
            supports_buttons: true,
        };

        let handshake = json!({
            "v": 1,
            "client_id": client_id,
        });
        conn.write_frame(OP_HANDSHAKE, &handshake)
            .await
            .map_err(|e| ConnectPathErr::Transient(format!("Handshake write error: {e}")))?;

        let reply = conn
            .read_reply(None, Duration::from_secs(5))
            .await
            .map_err(|e| ConnectPathErr::Transient(format!("Handshake read error: {e}")))?;

        let evt = reply.get("evt").and_then(|v| v.as_str()).unwrap_or("");
        if evt == "ERROR" {
            let msg = reply
                .pointer("/data/message")
                .and_then(|v| v.as_str())
                .unwrap_or("Application ID inválido o rechazado por Discord");
            return Err(ConnectPathErr::Fatal(format!(
                "Discord rechazó la conexión: {msg}"
            )));
        }

        if evt == "READY" {
            let global_name = reply
                .pointer("/data/user/global_name")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let username = reply
                .pointer("/data/user/username")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            conn.username = global_name.or(username);
            return Ok(conn);
        }

        Err(ConnectPathErr::Transient(
            "Respuesta inesperada en handshake de Discord".into(),
        ))
    }

    async fn write_frame(&mut self, opcode: u32, payload: &Value) -> Result<(), String> {
        let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let mut buf = Vec::with_capacity(8 + body.len());
        buf.extend_from_slice(&opcode.to_le_bytes());
        buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
        buf.extend_from_slice(&body);

        tokio::time::timeout(Duration::from_secs(3), self.pipe.write_all(&buf))
            .await
            .map_err(|_| "Timeout escribiendo en Discord IPC".to_string())?
            .map_err(|e| format!("Write IPC falló: {e}"))?;

        let _ = tokio::time::timeout(Duration::from_secs(2), self.pipe.flush()).await;
        Ok(())
    }

    async fn read_one_frame(&mut self, wait: Duration) -> Result<(u32, Value), String> {
        let mut header = [0u8; 8];
        tokio::time::timeout(wait, self.pipe.read_exact(&mut header))
            .await
            .map_err(|_| "Timeout leyendo respuesta de Discord IPC".to_string())?
            .map_err(|e| format!("Read header IPC falló: {e}"))?;

        let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len > 1_048_576 {
            return Err(format!("Trama Discord IPC demasiado grande ({len} bytes)"));
        }

        let mut body = vec![0u8; len];
        if len > 0 {
            tokio::time::timeout(wait, self.pipe.read_exact(&mut body))
                .await
                .map_err(|_| "Timeout leyendo cuerpo de Discord IPC".to_string())?
                .map_err(|e| format!("Read body IPC falló: {e}"))?;
        }

        let val: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        Ok((opcode, val))
    }

    async fn read_reply(
        &mut self,
        expected_nonce: Option<&str>,
        total_timeout: Duration,
    ) -> Result<Value, String> {
        let deadline = Instant::now() + total_timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("Timeout esperando respuesta de Discord".into());
            }
            let (op, val) = self.read_one_frame(remaining).await?;
            match op {
                OP_PING => {
                    let _ = self.write_frame(OP_PONG, &val).await;
                }
                OP_CLOSE => {
                    let msg = val
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Discord cerró el canal IPC");
                    return Err(msg.to_string());
                }
                OP_FRAME => {
                    if let Some(exp) = expected_nonce {
                        let got = val.get("nonce").and_then(|v| v.as_str());
                        if got == Some(exp) || val.get("evt").and_then(|v| v.as_str()) == Some("ERROR") {
                            return Ok(val);
                        }
                    } else {
                        return Ok(val);
                    }
                }
                _ => {}
            }
        }
    }

    async fn send_activity_raw(&mut self, activity: Option<Value>) -> Result<Value, String> {
        self.nonce_seq = self.nonce_seq.wrapping_add(1);
        let nonce = format!("sh-{}", self.nonce_seq);
        let pid = std::process::id();

        let args = match activity {
            Some(act) => json!({ "pid": pid, "activity": act }),
            None => json!({ "pid": pid, "activity": Value::Null }),
        };

        let frame = json!({
            "cmd": "SET_ACTIVITY",
            "args": args,
            "nonce": nonce,
        });

        self.write_frame(OP_FRAME, &frame).await?;
        self.read_reply(Some(&nonce), Duration::from_secs(3)).await
    }

    async fn handle_incoming_readable(&mut self) -> Result<(), String> {
        // Tokio marca NamedPipeClient como especulativamente legible en Windows hasta que try_read devuelva WouldBlock.
        // NUNCA hacer timeout read_exact sin comprobar primero con try_read; de lo contrario un pipe sano en reposo
        // dispara Timeout a los 600ms y desconecta Discord tras ~1 segundo.
        let mut first = [0u8; 1];
        match self.pipe.try_read(&mut first) {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                return Ok(());
            }
            Ok(0) => {
                return Err("Discord cerró el canal IPC".into());
            }
            Err(e) => {
                return Err(format!("Canal IPC desconectado: {e}"));
            }
            Ok(_) => {}
        }

        let mut rest = [0u8; 7];
        tokio::time::timeout(Duration::from_secs(2), self.pipe.read_exact(&mut rest))
            .await
            .map_err(|_| "Timeout leyendo cabecera entrante de Discord IPC".to_string())?
            .map_err(|e| format!("Read header entrante falló: {e}"))?;

        let header = [
            first[0], rest[0], rest[1], rest[2], rest[3], rest[4], rest[5], rest[6],
        ];
        let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len > 1_048_576 {
            return Err(format!("Trama Discord IPC demasiado grande ({len} bytes)"));
        }

        let mut body = vec![0u8; len];
        if len > 0 {
            tokio::time::timeout(Duration::from_secs(2), self.pipe.read_exact(&mut body))
                .await
                .map_err(|_| "Timeout leyendo cuerpo entrante de Discord IPC".to_string())?
                .map_err(|e| format!("Read body entrante falló: {e}"))?;
        }
        let val: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);

        match opcode {
            OP_PING => {
                self.write_frame(OP_PONG, &val).await?;
                Ok(())
            }
            OP_CLOSE => Err("Discord cerró la conexión".into()),
            _ => Ok(()),
        }
    }

    async fn close_gracefully(mut self) {
        let _ = self.send_activity_raw(None).await;
        let _ = self.write_frame(OP_CLOSE, &json!({})).await;
    }
}

// ============================================================================
// Worker principal de estado, portadas públicas y anti-parpadeo estilo Spotify
// ============================================================================

async fn worker_loop(
    mut rx: mpsc::UnboundedReceiver<RpcCommand>,
    mut cfg: DiscordRpcConfig,
    status: Arc<RwLock<DiscordRpcStatus>>,
    _db: Arc<Database>,
    http: Client,
    logger: Arc<DiagLogger>,
) {
    #[cfg(any(windows, unix))]
    let mut conn: Option<DiscordIpcConnection> = None;

    let mut latest_playback: Option<(DiscordPlaybackPayload, Instant)> = None;
    let mut last_sent: Option<SentSignature> = None;
    let mut last_ipc_write = Instant::now() - Duration::from_secs(10);
    let mut cover_cache: HashMap<String, Option<String>> = HashMap::new();

    // Timers internos (pausa con gracia de 1.6s, coalescencia de seek, reconexión cada 8s)
    let mut pending_sync_at: Option<Instant> = None;
    let mut next_reconnect_at = Instant::now();

    loop {
        let now = Instant::now();
        let mut wake_at = now + Duration::from_secs(8);
        if let Some(t) = pending_sync_at {
            if t < wake_at {
                wake_at = t;
            }
        }
        if cfg.enabled {
            #[cfg(any(windows, unix))]
            if conn.is_none() && next_reconnect_at < wake_at {
                wake_at = next_reconnect_at;
            }
        }

        let sleep_dur = wake_at.saturating_duration_since(now);
        #[cfg(any(windows, unix))]
        let mut pipe_ready = false;

        #[cfg(any(windows, unix))]
        let cmd_opt = {
            if let Some(ref c) = conn {
                tokio::select! {
                    cmd = rx.recv() => {
                        match cmd {
                            Some(c) => Some(c),
                            None => break,
                        }
                    }
                    _ = c.pipe.readable() => {
                        pipe_ready = true;
                        None
                    }
                    _ = tokio::time::sleep(sleep_dur) => None,
                }
            } else {
                tokio::select! {
                    cmd = rx.recv() => {
                        match cmd {
                            Some(c) => Some(c),
                            None => break,
                        }
                    }
                    _ = tokio::time::sleep(sleep_dur) => None,
                }
            }
        };

        #[cfg(not(any(windows, unix)))]
        let cmd_opt = tokio::select! {
            cmd = rx.recv() => {
                match cmd {
                    Some(c) => Some(c),
                    None => break,
                }
            }
            _ = tokio::time::sleep(sleep_dur) => None,
        };

        // Si Discord cerró el pipe o envió un PING mientras estábamos en reposo, atenderlo al instante
        #[cfg(any(windows, unix))]
        if pipe_ready {
            if let Some(ref mut c) = conn {
                if let Err(e) = c.handle_incoming_readable().await {
                    logger.info(
                        "discord",
                        &format!("Discord se cerró; esperando reconexión automática ({e})"),
                    );
                    conn = None;
                    last_sent = None;
                    if let Ok(mut st) = status.write() {
                        st.connected = false;
                        st.discord_username = None;
                        st.is_showing_presence = false;
                    }
                    next_reconnect_at = Instant::now() + Duration::from_secs(6);
                }
            }
        }

        let mut force_sync_now = false;
        let mut force_reconnect = false;

        if let Some(cmd) = cmd_opt {
            match cmd {
                RpcCommand::Shutdown(done_tx) => {
                    #[cfg(any(windows, unix))]
                    if let Some(c) = conn.take() {
                        c.close_gracefully().await;
                    }
                    let _ = done_tx.send(());
                    break;
                }
                RpcCommand::UpdateConfig(new_cfg) => {
                    let client_changed = new_cfg.client_id != cfg.client_id;
                    let enabled_changed = new_cfg.enabled != cfg.enabled;
                    cfg = new_cfg;
                    last_sent = None;

                    if !cfg.enabled {
                        pending_sync_at = None;
                        #[cfg(any(windows, unix))]
                        if let Some(c) = conn.take() {
                            c.close_gracefully().await;
                        }
                        if let Ok(mut st) = status.write() {
                            st.connected = false;
                            st.discord_username = None;
                            st.is_showing_presence = false;
                            st.last_error = None;
                        }
                        logger.info("discord", "Discord Rich Presence desactivado");
                    } else if client_changed || enabled_changed {
                        #[cfg(any(windows, unix))]
                        if let Some(c) = conn.take() {
                            c.close_gracefully().await;
                        }
                        force_reconnect = true;
                        force_sync_now = true;
                    } else {
                        force_sync_now = true;
                    }
                }
                RpcCommand::Reconnect => {
                    #[cfg(any(windows, unix))]
                    if let Some(c) = conn.take() {
                        c.close_gracefully().await;
                    }
                    last_sent = None;
                    force_reconnect = true;
                    force_sync_now = true;
                }
                RpcCommand::UpdatePlayback(pb) => {
                    let prev_track_id = latest_playback
                        .as_ref()
                        .and_then(|(p, _)| p.track.as_ref().map(|t| t.id.clone()));
                    let new_track_id = pb.track.as_ref().map(|t| t.id.clone());
                    let track_changed = prev_track_id != new_track_id;

                    // Guardar estado más reciente junto con su instante exacto
                    let is_playing = pb.is_playing;
                    let is_loading = pb.is_loading;
                    latest_playback = Some((pb, Instant::now()));

                    if cfg.enabled {
                        if is_playing {
                            // Reproduciendo: sincronizar pronto (con anti-spam si el usuario arrastra la barra)
                            let since_last = Instant::now().saturating_duration_since(last_ipc_write);
                            if track_changed || since_last >= Duration::from_millis(850) {
                                pending_sync_at = None;
                                force_sync_now = true;
                            } else {
                                pending_sync_at = Some(last_ipc_write + Duration::from_millis(900));
                            }
                        } else if is_loading {
                            // Cargando siguiente canción (~150ms): NO limpiar para evitar parpadeo en Discord
                            pending_sync_at = None;
                        } else {
                            // Pausado o detenido: esperar período de gracia estilo Spotify (1.6s)
                            let grace = if cfg.hide_when_paused {
                                Duration::from_millis(1600)
                            } else {
                                Duration::from_millis(900)
                            };
                            pending_sync_at = Some(Instant::now() + grace);
                        }
                    }
                }
            }
        }

        if !cfg.enabled {
            continue;
        }

        #[cfg(any(windows, unix))]
        {
            // 1. Conexión / Reconexión silenciosa a Discord IPC
            let should_try_connect =
                conn.is_none() && (force_reconnect || Instant::now() >= next_reconnect_at);
            if should_try_connect {
                match DiscordIpcConnection::connect(&cfg.client_id).await {
                    Ok(c) => {
                        let uname = c.username.clone();
                        logger.info(
                            "discord",
                            &format!(
                                "Conectado a Discord IPC ({}) [App ID: {}]",
                                uname.as_deref().unwrap_or("usuario conectado"),
                                cfg.client_id
                            ),
                        );
                        if let Ok(mut st) = status.write() {
                            st.connected = true;
                            st.discord_username = uname;
                            st.last_error = None;
                        }
                        conn = Some(c);
                        last_sent = None;
                        force_sync_now = true;
                    }
                    Err(e) => {
                        let is_not_running = e.contains("no está abierto");
                        if let Ok(mut st) = status.write() {
                            st.connected = false;
                            st.discord_username = None;
                            st.is_showing_presence = false;
                            st.last_error = if is_not_running { None } else { Some(e.clone()) };
                        }
                        if !is_not_running {
                            logger.warn("discord", "No se pudo conectar a Discord IPC", Some(e));
                        }
                        next_reconnect_at = Instant::now() + Duration::from_secs(8);
                    }
                }
            }

            // 2. Comprobar si toca ejecutar sincronización pendiente
            if let Some(due) = pending_sync_at {
                if Instant::now() >= due {
                    pending_sync_at = None;
                    force_sync_now = true;
                }
            }

            // 3. Aplicar presencia actual en Discord
            if force_sync_now {
                if let Some(ref mut c) = conn {
                    let sync_res = sync_presence_to_discord(
                        c,
                        &cfg,
                        latest_playback.as_ref(),
                        &mut last_sent,
                        &mut cover_cache,
                        &http,
                        &status,
                        &logger,
                    )
                    .await;

                    match sync_res {
                        Ok(did_write) => {
                            if did_write {
                                last_ipc_write = Instant::now();
                            }
                        }
                        Err(e) => {
                            logger.warn(
                                "discord",
                                "Canal Discord IPC interrumpido; se reintentará",
                                Some(e),
                            );
                            conn = None;
                            last_sent = None;
                            if let Ok(mut st) = status.write() {
                                st.connected = false;
                                st.discord_username = None;
                                st.is_showing_presence = false;
                            }
                            next_reconnect_at = Instant::now() + Duration::from_secs(5);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(any(windows, unix))]
#[allow(clippy::too_many_arguments)]
async fn sync_presence_to_discord(
    conn: &mut DiscordIpcConnection,
    cfg: &DiscordRpcConfig,
    playback: Option<&(DiscordPlaybackPayload, Instant)>,
    last_sent: &mut Option<SentSignature>,
    cover_cache: &mut HashMap<String, Option<String>>,
    http: &Client,
    status: &Arc<RwLock<DiscordRpcStatus>>,
    logger: &Arc<DiagLogger>,
) -> Result<bool, String> {
    let Some((pb, received_at)) = playback else {
        return clear_if_needed(conn, last_sent, status).await;
    };
    let Some(ref track) = pb.track else {
        return clear_if_needed(conn, last_sent, status).await;
    };

    // Si está cargando otra pista, no borrar ni enviar timestamps incompletos
    if !pb.is_playing && pb.is_loading {
        return Ok(false);
    }

    // Modo Spotify: ocultar presencia cuando está en pausa
    if !pb.is_playing && cfg.hide_when_paused {
        return clear_if_needed(conn, last_sent, status).await;
    }

    // Resolver enlace público de YouTube Music si existe
    let resolved_vid = pb
        .resolved_video_id
        .as_deref()
        .or(track.video_id.as_deref())
        .map(str::trim)
        .filter(|v| v.len() == 11);

    let music_url = pb
        .music_url
        .as_deref()
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string)
        .or_else(|| resolved_vid.map(|v| format!("https://music.youtube.com/watch?v={v}")));

    // Resolver portada pública HTTPS (incluso para canciones locales vía Deezer/iTunes)
    let public_cover = resolve_public_cover(track, resolved_vid, cover_cache, http).await;

    // Calcular timestamps en segundos Unix (igual que Spotify)
    let effective_dur = if pb.duration >= 1.0 {
        pb.duration
    } else if track.duration_seconds >= 1.0 {
        track.duration_seconds
    } else {
        0.0
    };

    let (start_epoch, end_epoch) = if pb.is_playing && effective_dur >= 1.0 {
        let now_f = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        // Avanzar el tiempo según cuánto ha transcurrido desde que llegó el snapshot
        let live_cur = (pb.current_time + received_at.elapsed().as_secs_f64()).clamp(0.0, effective_dur);
        let start = (now_f - live_cur).round() as i64;
        let end = (now_f + (effective_dur - live_cur)).round() as i64;
        if end > start {
            (Some(start), Some(end))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    let paused_shown = !pb.is_playing;

    // Comprobar si realmente cambió algo significativo (evita spam al IPC de Discord)
    if let Some(prev) = last_sent.as_ref() {
        let same_meta = prev.track_id == track.id
            && prev.is_playing == pb.is_playing
            && prev.paused_shown == paused_shown
            && prev.display_mode == cfg.display_mode
            && prev.show_buttons == cfg.show_buttons
            && prev.cover_url == public_cover
            && prev.music_url == music_url;

        if same_meta {
            let drift_ok = match (prev.start_epoch, start_epoch, prev.end_epoch, end_epoch) {
                (Some(ps), Some(ns), Some(pe), Some(ne)) => {
                    (ps - ns).abs() <= 2 && (pe - ne).abs() <= 2
                }
                (None, None, None, None) => true,
                _ => false,
            };
            if drift_ok {
                return Ok(false);
            }
        }
    }

    // Construir campos estilo Spotify
    let details = clamp_discord_text(&track.title, "Sin título");
    let raw_artist = if track.artist.trim().is_empty() {
        "Artista desconocido".to_string()
    } else {
        track.artist.trim().to_string()
    };
    let state_text = if paused_shown {
        clamp_discord_text(&format!("{raw_artist} · En pausa"), "En pausa")
    } else {
        clamp_discord_text(&raw_artist, "Artista")
    };
    let album_label = clean_album_name(&track.album);

    let status_display_num: u8 = match cfg.display_mode.as_str() {
        "artist" => 1,
        "song" => 2,
        _ => 0,
    };

    // Construir y enviar actividad con auto-rescate si una versión vieja de Discord rechaza campos nuevos
    let mut attempt_display_type = conn.supports_status_display_type;
    let mut attempt_buttons = conn.supports_buttons && cfg.show_buttons && music_url.is_some();

    let mut reply_ok = false;
    let mut last_discord_err: Option<String> = None;

    for _ in 0..3 {
        let activity = build_activity_json(
            &details,
            &state_text,
            &album_label,
            public_cover.as_deref(),
            start_epoch,
            end_epoch,
            if attempt_display_type {
                Some(status_display_num)
            } else {
                None
            },
            if attempt_buttons {
                music_url.as_deref()
            } else {
                None
            },
        );

        let reply = conn.send_activity_raw(Some(activity)).await?;
        let evt = reply.get("evt").and_then(|v| v.as_str()).unwrap_or("");
        if evt != "ERROR" {
            reply_ok = true;
            break;
        }

        let err_msg = reply
            .pointer("/data/message")
            .and_then(|v| v.as_str())
            .unwrap_or("Error desconocido de Discord")
            .to_string();
        last_discord_err = Some(err_msg.clone());

        if attempt_display_type {
            attempt_display_type = false;
            conn.supports_status_display_type = false;
            logger.warn(
                "discord",
                "Discord rechazó status_display_type; usando modo compatible",
                Some(err_msg),
            );
            continue;
        }
        if attempt_buttons {
            attempt_buttons = false;
            conn.supports_buttons = false;
            logger.warn(
                "discord",
                "Discord rechazó buttons en actividad Listening; usando modo limpio",
                Some(err_msg),
            );
            continue;
        }
        break;
    }

    if !reply_ok {
        let msg = last_discord_err.unwrap_or_else(|| "Discord rechazó SET_ACTIVITY".into());
        logger.error("discord", "No se pudo actualizar presencia en Discord", Some(msg.clone()));
        if let Ok(mut st) = status.write() {
            st.last_error = Some(msg);
        }
        return Ok(true);
    }

    *last_sent = Some(SentSignature {
        track_id: track.id.clone(),
        is_playing: pb.is_playing,
        paused_shown,
        start_epoch,
        end_epoch,
        display_mode: cfg.display_mode.clone(),
        show_buttons: cfg.show_buttons,
        cover_url: public_cover.clone(),
        music_url: music_url.clone(),
    });

    if let Ok(mut st) = status.write() {
        st.is_showing_presence = true;
        st.active_title = Some(track.title.clone());
        st.active_artist = Some(raw_artist);
        st.active_album = Some(album_label);
        st.active_cover = public_cover;
        st.active_music_url = music_url;
        st.last_error = None;
    }

    Ok(true)
}

#[cfg(any(windows, unix))]
async fn clear_if_needed(
    conn: &mut DiscordIpcConnection,
    last_sent: &mut Option<SentSignature>,
    status: &Arc<RwLock<DiscordRpcStatus>>,
) -> Result<bool, String> {
    if last_sent.is_none() {
        if let Ok(mut st) = status.write() {
            st.is_showing_presence = false;
        }
        return Ok(false);
    }

    let _ = conn.send_activity_raw(None).await?;
    *last_sent = None;
    if let Ok(mut st) = status.write() {
        st.is_showing_presence = false;
        st.active_title = None;
        st.active_artist = None;
        st.active_album = None;
        st.active_cover = None;
        st.active_music_url = None;
        st.last_error = None;
    }
    Ok(true)
}

#[allow(clippy::too_many_arguments)]
fn build_activity_json(
    details: &str,
    state: &str,
    album_text: &str,
    large_image: Option<&str>,
    start_epoch: Option<i64>,
    end_epoch: Option<i64>,
    status_display_type: Option<u8>,
    music_url: Option<&str>,
) -> Value {
    let mut act = serde_json::Map::new();
    // Tipo 2 = Listening ("Escuchando SolarHaze")
    act.insert("type".into(), json!(2));
    if let Some(sdt) = status_display_type {
        act.insert("status_display_type".into(), json!(sdt));
    }
    act.insert("details".into(), json!(details));
    act.insert("state".into(), json!(state));

    if let (Some(s), Some(e)) = (start_epoch, end_epoch) {
        act.insert("timestamps".into(), json!({ "start": s, "end": e }));
    }

    if let Some(img) = large_image {
        act.insert(
            "assets".into(),
            json!({
                "large_image": img,
                "large_text": album_text,
            }),
        );
    }

    if let Some(url) = music_url {
        act.insert(
            "buttons".into(),
            json!([
                {
                    "label": "Escuchar en YouTube Music",
                    "url": url,
                }
            ]),
        );
    }

    Value::Object(act)
}

/// Sanitiza texto para Discord RPC (mínimo 2 bytes, máximo 128 caracteres).
fn clamp_discord_text(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    let base = if trimmed.is_empty() { fallback } else { trimmed };
    let mut chars: Vec<char> = base.chars().collect();
    if chars.len() > 125 {
        chars.truncate(124);
        chars.push('…');
    }
    let mut out: String = chars.into_iter().collect();
    if out.len() < 2 {
        out.push(' ');
    }
    out
}

fn clean_album_name(raw: &str) -> String {
    let t = raw.trim();
    let lower = t.to_lowercase();
    if t.is_empty()
        || lower == "local"
        || lower == "unknown"
        || lower == "unknown album"
        || lower == "desconocido"
        || lower == "youtube"
        || lower == "youtube music"
        || lower == "online"
    {
        return "SolarHaze".into();
    }
    clamp_discord_text(t, "SolarHaze")
}

// ============================================================================
// Resolución de carátula pública HTTPS (incluye canciones locales vía Deezer/iTunes)
// ============================================================================

fn extract_direct_public_cover(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }

    // Desenvolver /img-proxy?url=... de nuestro proxy local
    let unwrapped = if let Some(idx) = s.find("/img-proxy?url=") {
        let tail = &s[idx + 15..];
        let encoded = tail.split('&').next().unwrap_or(tail);
        urlencoding::decode(encoded).ok().map(|c| c.into_owned())
    } else {
        Some(s.to_string())
    }?;

    if !unwrapped.starts_with("https://") {
        return None;
    }
    if unwrapped.contains("127.0.0.1") || unwrapped.contains("localhost") {
        return None;
    }

    // Mejorar resolución de miniaturas de Google/YouTube Music (w60/w120 -> w544 cuadrado HD)
    let upgraded = upgrade_google_thumb(&unwrapped);
    if upgraded.len() <= 256 {
        Some(upgraded)
    } else if unwrapped.len() <= 256 {
        Some(unwrapped)
    } else {
        None
    }
}

fn upgrade_google_thumb(url: &str) -> String {
    if (url.contains("lh3.googleusercontent.com") || url.contains("yt3.ggpht.com"))
        && url.contains("=w")
    {
        if let Some(pos) = url.rfind("=w") {
            let candidate = format!("{}=w544-h544-l90-rj", &url[..pos]);
            if candidate.len() <= 256 {
                return candidate;
            }
        }
    }
    url.to_string()
}

async fn resolve_public_cover(
    track: &Track,
    resolved_vid: Option<&str>,
    cache: &mut HashMap<String, Option<String>>,
    http: &Client,
) -> Option<String> {
    // 1. Si ya trae una URL pública HTTPS válida, usarla directo (0 ms)
    if let Some(url) = extract_direct_public_cover(track.cover.as_deref()) {
        return Some(url);
    }

    // 2. Caché en RAM por artista+título (evita repetir consultas para canciones locales)
    let key = normalize_key(&track.artist, &track.title);
    if let Some(cached) = cache.get(&key) {
        if cached.is_some() {
            return cached.clone();
        }
        // Si falló antes pero ahora sí tenemos video_id de YouTube, usar hqdefault
        if let Some(vid) = resolved_vid {
            return Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"));
        }
        return None;
    }

    // 3. Buscar portada pública cuadrada HD para pistas locales/descargadas (Deezer -> iTunes)
    let clean_title = clean_search_term(&track.title);
    let clean_artist = clean_search_term(&track.artist);
    let mut found: Option<String> = None;

    if !clean_title.is_empty() {
        found = lookup_deezer_cover(http, &clean_title, &clean_artist).await;
        if found.is_none() {
            found = lookup_itunes_cover(http, &clean_title, &clean_artist).await;
        }
    }

    // 4. Respaldo YouTube thumbnail si existe video_id
    if found.is_none() {
        if let Some(vid) = resolved_vid {
            found = Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"));
        }
    }

    if cache.len() > 300 {
        cache.clear();
    }
    cache.insert(key, found.clone());
    found
}

fn clean_search_term(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    // Quitar extensiones o paréntesis ruidosos de archivos locales
    for suffix in [".mp3", ".m4a", ".flac", ".wav", ".ogg", ".opus"] {
        if s.to_lowercase().ends_with(suffix) {
            let new_len = s.len().saturating_sub(suffix.len());
            s.truncate(new_len);
        }
    }
    s.trim().to_string()
}

fn fuzzy_title_matches(expected: &str, candidate: &str) -> bool {
    let norm = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let a = norm(expected);
    let b = norm(candidate);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b || a.contains(&b) || b.contains(&a)
}

async fn lookup_deezer_cover(http: &Client, title: &str, artist: &str) -> Option<String> {
    let q = if artist.is_empty() || artist.eq_ignore_ascii_case("artista desconocido") {
        title.to_string()
    } else {
        format!("{artist} {title}")
    };
    let url = format!(
        "https://api.deezer.com/search?q={}&limit=4",
        urlencoding::encode(&q)
    );
    let resp = http
        .get(&url)
        .timeout(Duration::from_millis(2400))
        .send()
        .await
        .ok()?;
    let json: Value = resp.json().await.ok()?;
    let items = json.get("data")?.as_array()?;

    for item in items {
        let cand_title = item.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let cand_artist = item
            .pointer("/artist/name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let title_ok = fuzzy_title_matches(title, cand_title);
        let artist_ok = artist.is_empty() || fuzzy_title_matches(artist, cand_artist);
        if title_ok && artist_ok {
            let cover = item
                .pointer("/album/cover_big")
                .or_else(|| item.pointer("/album/cover_xl"))
                .or_else(|| item.pointer("/album/cover_medium"))
                .and_then(|v| v.as_str())
                .filter(|u| u.starts_with("https://") && u.len() <= 256);
            if let Some(c) = cover {
                return Some(c.to_string());
            }
        }
    }
    None
}

async fn lookup_itunes_cover(http: &Client, title: &str, artist: &str) -> Option<String> {
    let q = if artist.is_empty() || artist.eq_ignore_ascii_case("artista desconocido") {
        title.to_string()
    } else {
        format!("{artist} {title}")
    };
    let url = format!(
        "https://itunes.apple.com/search?term={}&entity=song&limit=4",
        urlencoding::encode(&q)
    );
    let resp = http
        .get(&url)
        .timeout(Duration::from_millis(2400))
        .send()
        .await
        .ok()?;
    let json: Value = resp.json().await.ok()?;
    let items = json.get("results")?.as_array()?;

    for item in items {
        let cand_title = item.get("trackName").and_then(|v| v.as_str()).unwrap_or("");
        let cand_artist = item.get("artistName").and_then(|v| v.as_str()).unwrap_or("");
        let title_ok = fuzzy_title_matches(title, cand_title);
        let artist_ok = artist.is_empty() || fuzzy_title_matches(artist, cand_artist);
        if title_ok && artist_ok {
            if let Some(art) = item.get("artworkUrl100").and_then(|v| v.as_str()) {
                let hd = art.replace("100x100bb", "600x600bb");
                if hd.starts_with("https://") && hd.len() <= 256 {
                    return Some(hd);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_discord_helpers() {
        assert_eq!(clamp_discord_text("X", "Fallback"), "X ");
        assert_eq!(clamp_discord_text("", "Fallback"), "Fallback");
        assert_eq!(clean_album_name("Local"), "SolarHaze");
        assert_eq!(clean_album_name("Random Access Memories"), "Random Access Memories");
        assert_eq!(
            upgrade_google_thumb("https://lh3.googleusercontent.com/abc=w120-h120-l90-rj"),
            "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj"
        );
        assert_eq!(
            extract_direct_public_cover(Some(
                "http://127.0.0.1:50000/img-proxy?url=https%3A%2F%2Fi.scdn.co%2Fimage%2Fab67616d0000b273test"
            )),
            Some("https://i.scdn.co/image/ab67616d0000b273test".to_string())
        );
    }

    #[test]
    fn test_discord_ipc_and_local_cover_live() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let http = Client::builder().build().unwrap();
            let mut cache = HashMap::new();

            // 1. Verificar resolución de portada pública para pista LOCAL (sin URL pública)
            let local_track = Track {
                id: "local_test".into(),
                title: "Instant Crush".into(),
                artist: "Daft Punk".into(),
                album: "Random Access Memories".into(),
                duration_seconds: 337.0,
                cover: Some("http://127.0.0.1:51234/cover/local_hash.jpg".into()),
                file_path: Some("C:\\Music\\instant_crush.flac".into()),
                folder_id: Some(1),
                is_online: false,
                is_spotify: false,
                is_download: false,
                video_id: None,
                source: Some("Local".into()),
                format: Some("FLAC".into()),
                play_count: 1,
                added_at: None,
            };
            let cover = resolve_public_cover(&local_track, None, &mut cache, &http).await;
            println!("[TEST] Local cover resolved: {:?}", cover);
            assert!(cover.as_deref().unwrap_or("").starts_with("https://"));

            // 2. Probar conexión real a Discord IPC con el Application ID de SolarHaze
            #[cfg(windows)]
            match DiscordIpcConnection::connect(DEFAULT_DISCORD_CLIENT_ID).await {
                Ok(mut conn) => {
                    println!(
                        "[TEST] Discord IPC READY! Usuario conectado: {:?}",
                        conn.username
                    );
                    let now_s = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_secs() as i64;

                    // Probar payload completo estilo Spotify (type 2 + status_display_type + timestamps + cover + button)
                    let act = build_activity_json(
                        "Instant Crush",
                        "Daft Punk",
                        "Random Access Memories",
                        cover.as_deref(),
                        Some(now_s - 42),
                        Some(now_s + 295),
                        Some(0),
                        Some("https://music.youtube.com/watch?v=a5uQMwRMHcs"),
                    );
                    let reply = conn.send_activity_raw(Some(act)).await.expect("SET_ACTIVITY");
                    println!("[TEST] Discord SET_ACTIVITY reply: {}", reply);
                    assert_ne!(
                        reply.get("evt").and_then(|v| v.as_str()),
                        Some("ERROR"),
                        "Discord rechazó el payload: {}",
                        reply
                    );

                    // Probar también status_display_type = 1 (Artista)
                    let act_artist = build_activity_json(
                        "Instant Crush",
                        "Daft Punk",
                        "Random Access Memories",
                        cover.as_deref(),
                        Some(now_s - 43),
                        Some(now_s + 294),
                        Some(1),
                        Some("https://music.youtube.com/watch?v=a5uQMwRMHcs"),
                    );
                    let reply2 = conn
                        .send_activity_raw(Some(act_artist))
                        .await
                        .expect("SET_ACTIVITY artist mode");
                    println!("[TEST] Discord status_display_type=1 reply: {}", reply2);

                    // Verificar estabilidad durante 4 segundos con pipe.readable() activo (cero desconexiones ni busy-spin)
                    let hold_until = Instant::now() + Duration::from_secs(4);
                    let mut wake_count = 0u32;
                    while Instant::now() < hold_until {
                        let rem = hold_until.saturating_duration_since(Instant::now());
                        tokio::select! {
                            r = conn.pipe.readable() => {
                                r.expect("readable");
                                wake_count += 1;
                                conn.handle_incoming_readable().await.expect("must stay connected while idle!");
                                assert!(wake_count < 10, "Busy-spin detectado en pipe.readable(): {}", wake_count);
                            }
                            _ = tokio::time::sleep(rem) => {}
                        }
                    }
                    println!("[TEST] Conexión estable 4s continuos sin desconexiones (wakes={})", wake_count);

                    // Limpiar presencia inmediatamente al terminar el test
                    conn.close_gracefully().await;
                    println!("[TEST] Presencia limpiada correctamente al cerrar.");
                }
                Err(e) => {
                    println!("[TEST] Discord no abierto ahora mismo ({e}); helpers y portada verificados OK.");
                }
            }
        });
    }

    #[cfg(windows)]
    #[test]
    fn test_discord_ipc_protocol_e2e_mock_pipe() {
        use tokio::net::windows::named_pipe::ServerOptions;

        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let pipe_name = format!(r"\\.\pipe\solarhaze-discord-test-{}", std::process::id());
            let mut server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(&pipe_name)
                .expect("create mock named pipe");

            let srv_task = tokio::spawn(async move {
                server.connect().await.expect("accept client");

                async fn srv_read(
                    s: &mut tokio::net::windows::named_pipe::NamedPipeServer,
                ) -> (u32, Value) {
                    let mut hdr = [0u8; 8];
                    s.read_exact(&mut hdr).await.expect("srv read hdr");
                    let op = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
                    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
                    let mut buf = vec![0u8; len];
                    if len > 0 {
                        s.read_exact(&mut buf).await.expect("srv read body");
                    }
                    (op, serde_json::from_slice(&buf).unwrap_or(Value::Null))
                }

                async fn srv_write(
                    s: &mut tokio::net::windows::named_pipe::NamedPipeServer,
                    op: u32,
                    v: &Value,
                ) {
                    let body = serde_json::to_vec(v).unwrap();
                    let mut out = Vec::with_capacity(8 + body.len());
                    out.extend_from_slice(&op.to_le_bytes());
                    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
                    out.extend_from_slice(&body);
                    s.write_all(&out).await.expect("srv write");
                    let _ = s.flush().await;
                }

                // 1. Handshake
                let (op, hs) = srv_read(&mut server).await;
                assert_eq!(op, OP_HANDSHAKE);
                assert_eq!(
                    hs.get("client_id").and_then(|v| v.as_str()),
                    Some(DEFAULT_DISCORD_CLIENT_ID)
                );
                srv_write(
                    &mut server,
                    OP_FRAME,
                    &json!({
                        "cmd": "DISPATCH",
                        "evt": "READY",
                        "data": { "user": { "username": "solar_tester", "global_name": "Solar Tester" } }
                    }),
                )
                .await;

                // 2. Primer SET_ACTIVITY -> comprobar estructura estilo Spotify y responder OK
                let (op, f1) = srv_read(&mut server).await;
                assert_eq!(op, OP_FRAME);
                assert_eq!(f1.get("cmd").and_then(|v| v.as_str()), Some("SET_ACTIVITY"));
                assert_eq!(f1.pointer("/args/activity/type").and_then(|v| v.as_i64()), Some(2));
                assert_eq!(
                    f1.pointer("/args/activity/status_display_type").and_then(|v| v.as_i64()),
                    Some(0)
                );
                assert_eq!(
                    f1.pointer("/args/activity/details").and_then(|v| v.as_str()),
                    Some("Instant Crush")
                );
                assert_eq!(
                    f1.pointer("/args/activity/state").and_then(|v| v.as_str()),
                    Some("Daft Punk")
                );
                assert!(f1.pointer("/args/activity/timestamps/start").and_then(|v| v.as_i64()).is_some());
                assert!(f1.pointer("/args/activity/timestamps/end").and_then(|v| v.as_i64()).is_some());
                let nonce1 = f1.get("nonce").and_then(|v| v.as_str()).unwrap().to_string();
                srv_write(
                    &mut server,
                    OP_FRAME,
                    &json!({ "cmd": "SET_ACTIVITY", "nonce": nonce1, "evt": null, "data": {} }),
                )
                .await;

                // 3. Enviar PING desde servidor y verificar PONG del cliente
                srv_write(&mut server, OP_PING, &json!({ "nonce": "ping-1" })).await;
                let (op, pong) = srv_read(&mut server).await;
                assert_eq!(op, OP_PONG);
                assert_eq!(pong.get("nonce").and_then(|v| v.as_str()), Some("ping-1"));

                // 4. Close gracefully -> debe limpiar activity=null y luego OP_CLOSE
                let (op, clear_f) = srv_read(&mut server).await;
                assert_eq!(op, OP_FRAME);
                assert!(clear_f.pointer("/args/activity").map(|v| v.is_null()).unwrap_or(false));
                let nonce2 = clear_f.get("nonce").and_then(|v| v.as_str()).unwrap().to_string();
                srv_write(
                    &mut server,
                    OP_FRAME,
                    &json!({ "cmd": "SET_ACTIVITY", "nonce": nonce2, "evt": null, "data": null }),
                )
                .await;

                let (op, _) = srv_read(&mut server).await;
                assert_eq!(op, OP_CLOSE);
            });

            let mut client = DiscordIpcConnection::connect_path(&pipe_name, DEFAULT_DISCORD_CLIENT_ID)
                .await
                .map_err(|_| "connect_path failed")
                .expect("client connected");
            assert_eq!(client.username.as_deref(), Some("Solar Tester"));

            let now_s = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
            let act = build_activity_json(
                "Instant Crush",
                "Daft Punk",
                "Random Access Memories",
                Some("https://cdn-images.dzcdn.net/images/cover/test/500x500.jpg"),
                Some(now_s - 30),
                Some(now_s + 210),
                Some(0),
                Some("https://music.youtube.com/watch?v=a5uQMwRMHcs"),
            );
            let rep = client.send_activity_raw(Some(act)).await.expect("send act");
            assert_ne!(rep.get("evt").and_then(|v| v.as_str()), Some("ERROR"));

            // Procesar PING entrante y responder PONG
            client.pipe.readable().await.expect("readable");
            client.handle_incoming_readable().await.expect("pong ok");

            // Cierre limpio
            client.close_gracefully().await;
            srv_task.await.expect("server assertions passed");
        });
    }
}
