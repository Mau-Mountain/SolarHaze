use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_seconds: f64,
    pub cover: Option<String>,
    pub file_path: Option<String>,
    pub folder_id: Option<i64>,
    pub is_online: bool,
    pub is_spotify: bool,
    pub is_download: bool,
    pub video_id: Option<String>,
    pub source: Option<String>,
    pub format: Option<String>,
    pub play_count: i64,
    pub added_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderInfo {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub track_count: i64,
    pub sample_cover: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistSummary {
    pub name: String,
    pub browse_id: Option<String>,
    pub thumbnail: Option<String>,
    pub subscribers: Option<String>,
    pub is_online: bool,
    pub track_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<String>,
    pub cover: Option<String>,
    pub is_online: bool,
    pub track_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchBundle {
    pub local_tracks: Vec<Track>,
    pub online_tracks: Vec<Track>,
    pub online_artists: Vec<ArtistSummary>,
    pub online_albums: Vec<AlbumSummary>,
    #[serde(default)]
    pub online_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamResolution {
    pub audio_url: String,
    #[serde(default)]
    pub fallback_audio_url: Option<String>,
    #[serde(default)]
    pub compat_audio_url: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub fallback_mime_type: Option<String>,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub fallback_codec: Option<String>,
    pub raw_url: Option<String>,
    pub video_id: Option<String>,
    pub youtube_url: Option<String>,
    pub music_url: Option<String>,
    pub resolved_title: Option<String>,
    pub resolved_artist: Option<String>,
    #[serde(default)]
    pub resolved_cover: Option<String>,
    #[serde(default)]
    pub resolved_duration: Option<f64>,
    pub source_label: String,
    pub is_local: bool,
    pub elapsed_ms: u128,
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoverWeeklyResponse {
    pub title: String,
    pub cover: Option<String>,
    pub tracks: Vec<Track>,
    pub total_duration: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistProfile {
    pub name: String,
    pub browse_id: Option<String>,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub bio: Option<String>,
    pub bio_source: Option<String>,
    #[serde(default)]
    pub bio_url: Option<String>,
    pub listeners: Option<String>,
    #[serde(default)]
    pub listeners_source: Option<String>,
    #[serde(default)]
    pub not_found: bool,
    pub genres: Vec<String>,
    pub songs: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsLine {
    pub time: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsResponse {
    pub synced: bool,
    pub lines: Vec<LyricsLine>,
    pub plain: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslatedLyricLine {
    pub time: f64,
    pub original: String,
    pub translation: String,
    pub romaji: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslatedLyricsResponse {
    pub track_key: String,
    pub source_lang: String,
    pub target_lang: String,
    pub is_japanese: bool,
    pub lines: Vec<TranslatedLyricLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MobilePalette {
    pub c1: String,
    pub c2: String,
    pub c3: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MobileDesktopState {
    pub current_track: Option<Track>,
    pub is_playing: bool,
    pub is_loading: bool,
    pub current_time: f64,
    pub duration: f64,
    pub volume: f64,
    pub shuffle: bool,
    pub repeat_mode: String,
    pub queue: Vec<Track>,
    pub queue_index: i64,
    pub favorite_ids: Vec<String>,
    pub palette: Option<MobilePalette>,
    #[serde(default)]
    pub ui_lang: Option<String>,
    #[serde(default)]
    pub lyrics_lang: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobileServerStatus {
    pub running: bool,
    pub port: u16,
    pub https_port: u16,
    pub lan_ip: String,
    pub url: String,
    pub display_url: String,
    pub mdns_host: String,
    pub mdns_url: String,
    pub mdns_display_url: String,
    pub mdns_active: bool,
    pub https_active: bool,
    pub https_url: String,
    pub https_display_url: String,
    pub https_ip_url: String,
    pub https_ip_display_url: String,
    pub cert_setup_url: String,
    pub token: String,
    #[serde(default)]
    pub require_token: bool,
    pub connected_clients: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemMetrics {
    pub proxy_port: u16,
    pub cached_streams: usize,
    pub cached_video_ids: i64,
    pub local_tracks: i64,
    pub downloaded_tracks: i64,
    pub ytdlp_ready: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordRpcConfig {
    pub enabled: bool,
    pub client_id: String,
    /// "app" (0 = Escuchando SolarHaze), "artist" (1 = Escuchando Artista), "song" (2 = Escuchando Canción)
    pub display_mode: String,
    /// true = estilo Spotify (oculta presencia al pausar); false = muestra "En pausa"
    pub hide_when_paused: bool,
    /// Muestra botón "Escuchar en YouTube Music" cuando hay enlace disponible
    pub show_buttons: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordRpcStatus {
    pub enabled: bool,
    pub connected: bool,
    pub discord_username: Option<String>,
    pub client_id: String,
    pub display_mode: String,
    pub hide_when_paused: bool,
    pub show_buttons: bool,
    pub is_showing_presence: bool,
    pub active_title: Option<String>,
    pub active_artist: Option<String>,
    pub active_album: Option<String>,
    pub active_cover: Option<String>,
    pub active_music_url: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscordPlaybackPayload {
    pub track: Option<Track>,
    pub is_playing: bool,
    pub is_loading: bool,
    pub current_time: f64,
    pub duration: f64,
    pub resolved_video_id: Option<String>,
    pub music_url: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPreferences {
    pub discover_playlist_url: String,
    pub youtube_region: String,
    pub lyrics_lang: String,
    pub ui_lang: String,
    #[serde(default = "default_true")]
    pub background_server_enabled: bool,
    #[serde(default)]
    pub launch_at_startup: bool,
    pub has_aura_db: bool,
    pub app_version: String,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_name: String,
    pub release_notes: String,
    pub release_url: String,
    pub published_at: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: u64,
    pub install_mode: String,
    pub can_auto_install: bool,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProgressEvent {
    pub stage: String,
    pub percent: f64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticCheck {
    pub id: String,
    pub category: String,
    /// "ok" | "warn" | "error"
    pub status: String,
    pub title_es: String,
    pub title_en: String,
    pub detail_es: String,
    pub detail_en: String,
    pub suggestion_es: Option<String>,
    pub suggestion_en: Option<String>,
    pub latency_ms: Option<u128>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfDiagnosticsReport {
    pub generated_at: String,
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub distro: Option<String>,
    pub is_appimage: bool,
    pub proxy_port: u16,
    pub overall_status: String,
    pub checks: Vec<DiagnosticCheck>,
}
