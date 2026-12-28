use crate::models::{FolderInfo, Track, UserPreferences};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rusqlite::{params, Connection, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
    pub data_dir: PathBuf,
    pub covers_dir: PathBuf,
    pub downloads_dir: PathBuf,
    proxy_port: AtomicU16,
}

impl Database {
    pub fn open() -> Result<Self, String> {
        let app_data = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        let data_dir = app_data.join("SolarHaze");
        let covers_dir = data_dir.join("covers");
        let downloads_dir = dirs::audio_dir()
            .unwrap_or_else(|| data_dir.clone())
            .join("SolarHaze Offline");

        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&covers_dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&downloads_dir).map_err(|e| e.to_string())?;

        let db_path = data_dir.join("solarhaze.db");
        let conn = Connection::open(&db_path).map_err(|e| format!("DB open error: {e}"))?;
        let _ = conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;");

        let db = Self {
            conn: Mutex::new(conn),
            data_dir,
            covers_dir,
            downloads_dir,
            proxy_port: AtomicU16::new(0),
        };
        db.init_schema()?;
        db.import_aura_readonly_once();
        db.import_aura_favorites_once();
        db.migrate_yt_cache_v2();
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("In-mem DB error: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
            data_dir: PathBuf::from("."),
            covers_dir: PathBuf::from("."),
            downloads_dir: PathBuf::from("."),
            proxy_port: AtomicU16::new(0),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn set_proxy_port(&self, port: u16) {
        self.proxy_port.store(port, Ordering::Relaxed);
    }

    fn fix_cover(&self, raw: Option<String>) -> Option<String> {
        let s = raw?;
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }
        let port = self.proxy_port.load(Ordering::Relaxed);
        if port == 0 {
            return Some(trimmed.to_string());
        }
        // Solo reescribir puerto en URLs locales del proxy (NUNCA tocar https://cdn-images.dzcdn.net/.../cover/...)
        if trimmed.starts_with("http://127.0.0.1:") {
            if let Some(idx) = trimmed.find("/cover/") {
                let name = &trimmed[idx + 7..];
                if !name.is_empty() && !name.contains('/') {
                    return Some(format!("http://127.0.0.1:{port}/cover/{name}"));
                }
            }
            if let Some(idx) = trimmed.find("/local?p=") {
                let tail = &trimmed[idx + 9..];
                if !tail.is_empty() {
                    return Some(format!("http://127.0.0.1:{port}/local?p={tail}"));
                }
            }
            return Some(trimmed.to_string());
        }
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") || trimmed.starts_with("data:") {
            return Some(trimmed.to_string());
        }
        // Ruta local de archivo de carátula (ej. cover-cache importado de Aura Player) -> servir vía /local?p=base64url
        if Path::new(trimmed).exists() {
            let encoded = URL_SAFE_NO_PAD.encode(trimmed.as_bytes());
            return Some(format!("http://127.0.0.1:{port}/local?p={encoded}"));
        }
        None
    }

    fn import_aura_favorites_once(&self) {
        if self.get_setting("aura_favs_imported_v1").is_some() {
            return;
        }
        let _ = self.import_aura_favorites_readonly();
        let _ = self.set_setting("aura_favs_imported_v1", "1");
    }

    /// Importa en modo estrictamente SOLO LECTURA todos los "Me Gusta" (favoritos) de Aura Player.
    pub fn import_aura_favorites_readonly(&self) -> Result<usize, String> {
        let aura_db = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("aura-player")
            .join("aura-player.db");

        if !aura_db.exists() {
            return Ok(0);
        }
        let ro = Connection::open_with_flags(&aura_db, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| format!("No se pudo abrir aura-player.db en solo lectura: {e}"))?;

        let mut stmt = ro
            .prepare(
                "SELECT track_id, title, artist, album, duration, cover, path, source, added_at FROM favorites ORDER BY added_at ASC",
            )
            .map_err(|e| format!("Error leyendo favoritos de Aura Player: {e}"))?;

        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Option<String>>(0).unwrap_or(None).unwrap_or_default(),
                    r.get::<_, Option<String>>(1).unwrap_or(None).unwrap_or_default(),
                    r.get::<_, Option<String>>(2).unwrap_or(None).unwrap_or_else(|| "Artista".into()),
                    r.get::<_, Option<String>>(3).unwrap_or(None).unwrap_or_default(),
                    r.get::<_, Option<String>>(4).unwrap_or(None).unwrap_or_default(),
                    r.get::<_, Option<String>>(5).unwrap_or(None),
                    r.get::<_, Option<String>>(6).unwrap_or(None).unwrap_or_default(),
                    r.get::<_, Option<String>>(7).unwrap_or(None).unwrap_or_default(),
                    r.get::<_, Option<String>>(8).unwrap_or(None),
                ))
            })
            .map_err(|e| e.to_string())?;

        let mut imported = 0usize;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        for row in rows.flatten() {
            let (raw_id, title, artist, album, dur_str, cover, raw_path, raw_source, added_at) = row;
            if title.trim().is_empty() {
                continue;
            }
            let duration_seconds = parse_aura_duration(&dur_str);
            let src_lower = raw_source.to_lowercase();
            let is_local = src_lower == "local" || Path::new(&raw_path).exists();
            let is_spotify = src_lower == "spotify" || raw_id.starts_with("spotify_");
            let is_online = !is_local;

            let mut final_id = if !raw_id.trim().is_empty() {
                raw_id.trim().to_string()
            } else {
                format!("aura_fav_{}", normalize_key(&artist, &title))
            };

            let file_path = if is_local && Path::new(&raw_path).exists() {
                // Si la pista local ya fue escaneada en SolarHaze, usar su mismo ID para que el corazón se ilumine en Biblioteca
                if let Ok(local_id) = conn.query_row(
                    "SELECT id FROM tracks WHERE file_path=?1 LIMIT 1",
                    params![&raw_path],
                    |r| r.get::<_, String>(0),
                ) {
                    final_id = local_id;
                }
                Some(raw_path.clone())
            } else {
                None
            };

            let video_id = if !is_local && !is_spotify && raw_id.len() == 11 && raw_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                Some(raw_id.clone())
            } else {
                None
            };

            let clean_source = if is_local {
                "Local".to_string()
            } else if is_spotify {
                "Spotify".to_string()
            } else {
                "YouTube Music".to_string()
            };

            let clean_artist = artist.replace('\u{a0}', " ").trim().to_string();
            let affected = conn
                .execute(
                    "INSERT OR IGNORE INTO favorites(track_id, title, artist, album, duration_seconds, cover, file_path, is_online, is_spotify, video_id, source, added_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, COALESCE(?12, CURRENT_TIMESTAMP))",
                    params![
                        final_id,
                        title.trim(),
                        clean_artist,
                        album.trim(),
                        duration_seconds,
                        cover,
                        file_path,
                        is_online as i64,
                        is_spotify as i64,
                        video_id,
                        clean_source,
                        added_at
                    ],
                )
                .unwrap_or(0);
            if affected > 0 {
                imported += 1;
            }
        }
        Ok(imported)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS folders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT UNIQUE NOT NULL,
                name TEXT NOT NULL,
                added_at TEXT DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                duration_seconds REAL DEFAULT 0,
                cover TEXT,
                file_path TEXT UNIQUE NOT NULL,
                folder_id INTEGER,
                format TEXT DEFAULT 'AUDIO',
                play_count INTEGER DEFAULT 0,
                added_at TEXT DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS favorites (
                track_id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT DEFAULT '',
                duration_seconds REAL DEFAULT 0,
                cover TEXT,
                file_path TEXT,
                is_online INTEGER DEFAULT 0,
                is_spotify INTEGER DEFAULT 0,
                video_id TEXT,
                source TEXT,
                added_at TEXT DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id TEXT NOT NULL,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT DEFAULT '',
                duration_seconds REAL DEFAULT 0,
                cover TEXT,
                file_path TEXT,
                is_online INTEGER DEFAULT 0,
                is_spotify INTEGER DEFAULT 0,
                video_id TEXT,
                source TEXT,
                played_at TEXT DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS downloads (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT DEFAULT '',
                duration_seconds REAL DEFAULT 0,
                cover TEXT,
                file_path TEXT NOT NULL,
                youtube_id TEXT,
                norm_key TEXT NOT NULL,
                format TEXT DEFAULT 'M4A',
                downloaded_at TEXT DEFAULT CURRENT_TIMESTAMP
            );
            CREATE INDEX IF NOT EXISTS idx_downloads_norm ON downloads(norm_key);
            CREATE TABLE IF NOT EXISTS resolved_yt_cache (
                lookup_key TEXT PRIMARY KEY,
                video_id TEXT NOT NULL,
                title TEXT,
                artist TEXT,
                source TEXT,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS lyrics_translations_cache (
                cache_key TEXT PRIMARY KEY,
                source_lang TEXT,
                target_lang TEXT,
                payload_json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            ",
        )
        .map_err(|e| format!("Schema error: {e}"))?;
        Ok(())
    }

    /// Importa de forma estrictamente SOLO LECTURA las carpetas indexadas y descargas previas de Aura Player
    /// la primera vez que se inicia SolarHaze (sin tocar ni modificar Aura Player).
    fn import_aura_readonly_once(&self) {
        if self.get_setting("aura_imported_v2").is_some() {
            return;
        }
        let aura_db = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("aura-player")
            .join("aura-player.db");

        if aura_db.exists() {
            if let Ok(ro) = Connection::open_with_flags(&aura_db, OpenFlags::SQLITE_OPEN_READ_ONLY)
            {
                if let Ok(mut stmt) = ro.prepare("SELECT folder_path FROM indexed_folders") {
                    if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                        for fp in rows.flatten() {
                            let p = Path::new(&fp);
                            if p.exists() {
                                let name = p
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("Música")
                                    .to_string();
                                let _ = self.add_folder(&fp, &name);
                            }
                        }
                    }
                }
                if let Ok(mut stmt) = ro.prepare(
                    "SELECT title, artist_name, album_title, duration_seconds, cover_art_path, file_path, youtube_id, format FROM downloads",
                ) {
                    if let Ok(rows) = stmt.query_map([], |r| {
                        Ok((
                            r.get::<_, String>(0).unwrap_or_default(),
                            r.get::<_, Option<String>>(1).unwrap_or(None).unwrap_or_else(|| "Artista".into()),
                            r.get::<_, Option<String>>(2).unwrap_or(None).unwrap_or_default(),
                            r.get::<_, f64>(3).unwrap_or(0.0),
                            r.get::<_, Option<String>>(4).unwrap_or(None),
                            r.get::<_, String>(5).unwrap_or_default(),
                            r.get::<_, Option<String>>(6).unwrap_or(None),
                            r.get::<_, Option<String>>(7).unwrap_or(None).unwrap_or_else(|| "AUDIO".into()),
                        ))
                    }) {
                        for (title, artist, album, dur, cover, fpath, ytid, fmt) in rows.flatten() {
                            if Path::new(&fpath).exists() {
                                let _ = self.save_download(
                                    &format!("dl_{}", normalize_key(&artist, &title)),
                                    &title,
                                    &artist,
                                    &album,
                                    dur,
                                    cover.as_deref(),
                                    &fpath,
                                    ytid.as_deref(),
                                    &fmt,
                                );
                            }
                        }
                    }
                }
            }
        }
        let _ = self.set_setting("aura_imported_v2", "1");
    }

    pub fn has_aura_db(&self) -> bool {
        dirs::data_dir()
            .map(|d| d.join("aura-player").join("aura-player.db").exists())
            .unwrap_or(false)
    }

    pub fn is_background_server_enabled(&self) -> bool {
        self.get_setting("background_server_enabled")
            .map(|v| v.trim() != "0" && !v.trim().eq_ignore_ascii_case("false"))
            .unwrap_or(true)
    }

    pub fn get_user_preferences(&self) -> UserPreferences {
        let discover_playlist_url = self
            .get_setting("discover_playlist_url")
            .unwrap_or_default()
            .trim()
            .to_string();
        let youtube_region = self
            .get_setting("youtube_region")
            .map(|s| sanitize_region_code(&s))
            .unwrap_or_else(|| "US".into());
        let lyrics_lang = self
            .get_setting("lyrics_lang")
            .map(|s| sanitize_lyrics_lang(&s))
            .unwrap_or_else(|| "auto".into());
        let ui_lang = self
            .get_setting("ui_lang")
            .map(|s| sanitize_ui_lang(&s))
            .unwrap_or_else(|| "auto".into());
        UserPreferences {
            discover_playlist_url,
            youtube_region,
            lyrics_lang,
            ui_lang,
            background_server_enabled: self.is_background_server_enabled(),
            launch_at_startup: is_windows_startup_enabled(),
            has_aura_db: self.has_aura_db(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            platform: std::env::consts::OS.to_string(),
        }
    }

    pub fn save_user_preferences(
        &self,
        discover_playlist_url: &str,
        youtube_region: &str,
        lyrics_lang: &str,
        ui_lang: &str,
        background_server_enabled: Option<bool>,
        launch_at_startup: Option<bool>,
    ) -> Result<UserPreferences, String> {
        let clean_url = discover_playlist_url.trim();
        let clean_region = sanitize_region_code(youtube_region);
        let clean_lyrics = sanitize_lyrics_lang(lyrics_lang);
        let clean_ui = sanitize_ui_lang(ui_lang);
        self.set_setting("discover_playlist_url", clean_url)?;
        self.set_setting("youtube_region", &clean_region)?;
        self.set_setting("lyrics_lang", &clean_lyrics)?;
        self.set_setting("ui_lang", &clean_ui)?;
        if let Some(bg) = background_server_enabled {
            self.set_setting("background_server_enabled", if bg { "1" } else { "0" })?;
        }
        if let Some(startup) = launch_at_startup {
            set_windows_startup_enabled(startup)?;
        }
        Ok(self.get_user_preferences())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        conn.query_row("SELECT value FROM settings WHERE key=?1", params![key], |r| {
            r.get(0)
        })
        .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO settings(key, value) VALUES (?1, ?2)",
            params![key, value],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_folder(&self, folder_path: &str, name: &str) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR IGNORE INTO folders(path, name) VALUES (?1, ?2)",
            params![folder_path, name],
        )
        .map_err(|e| e.to_string())?;
        let id: i64 = conn
            .query_row(
                "SELECT id FROM folders WHERE path=?1",
                params![folder_path],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(id)
    }

    pub fn list_folders(&self) -> Result<Vec<FolderInfo>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT f.id, f.path, f.name,
                        (SELECT COUNT(*) FROM tracks t WHERE t.folder_id = f.id) as cnt,
                        (SELECT t.cover FROM tracks t WHERE t.folder_id = f.id AND t.cover IS NOT NULL LIMIT 1) as cov
                 FROM folders f ORDER BY f.name COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(FolderInfo {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    name: r.get(2)?,
                    track_count: r.get(3)?,
                    sample_cover: self.fix_cover(r.get(4)?),
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.flatten().collect())
    }

    pub fn upsert_tracks_batch(&self, tracks: &[Track]) -> Result<usize, String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let mut count = 0usize;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO tracks(id, title, artist, album, duration_seconds, cover, file_path, folder_id, format)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(file_path) DO UPDATE SET
                        title=excluded.title,
                        artist=excluded.artist,
                        album=excluded.album,
                        duration_seconds=excluded.duration_seconds,
                        cover=COALESCE(excluded.cover, tracks.cover),
                        folder_id=excluded.folder_id,
                        format=excluded.format",
                )
                .map_err(|e| e.to_string())?;
            for t in tracks {
                if let Some(fp) = &t.file_path {
                    stmt.execute(params![
                        t.id,
                        t.title,
                        t.artist,
                        t.album,
                        t.duration_seconds,
                        t.cover,
                        fp,
                        t.folder_id,
                        t.format.as_deref().unwrap_or("AUDIO")
                    ])
                    .map_err(|e| e.to_string())?;
                    count += 1;
                }
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(count)
    }

    pub fn list_local_tracks(&self, folder_id: Option<i64>) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let sql = if folder_id.is_some() {
            "SELECT id, title, artist, album, duration_seconds, cover, file_path, folder_id, format, play_count, added_at
             FROM tracks WHERE folder_id = ?1 ORDER BY artist COLLATE NOCASE ASC, title COLLATE NOCASE ASC"
        } else {
            "SELECT id, title, artist, album, duration_seconds, cover, file_path, folder_id, format, play_count, added_at
             FROM tracks ORDER BY artist COLLATE NOCASE ASC, title COLLATE NOCASE ASC"
        };
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let mapper = |r: &rusqlite::Row<'_>| -> rusqlite::Result<Track> {
            Ok(Track {
                id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_seconds: r.get(4)?,
                cover: self.fix_cover(r.get(5)?),
                file_path: r.get(6)?,
                folder_id: r.get(7)?,
                is_online: false,
                is_spotify: false,
                is_download: false,
                video_id: None,
                source: Some("Local".into()),
                format: r.get(8)?,
                play_count: r.get(9)?,
                added_at: r.get(10)?,
            })
        };
        let list: Vec<Track> = if let Some(fid) = folder_id {
            stmt.query_map(params![fid], mapper)
                .map_err(|e| e.to_string())?
                .flatten()
                .collect()
        } else {
            stmt.query_map([], mapper)
                .map_err(|e| e.to_string())?
                .flatten()
                .collect()
        };
        Ok(list)
    }

    pub fn search_local_tracks(&self, query: &str) -> Result<Vec<Track>, String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(vec![]);
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let escaped = escape_sqlite_like(trimmed);
        let like = format!("%{escaped}%");
        let mut stmt = conn
            .prepare(
                "SELECT id, title, artist, album, duration_seconds, cover, file_path, folder_id, format, play_count, added_at
                 FROM tracks
                 WHERE title LIKE ?1 ESCAPE '\\' OR artist LIKE ?1 ESCAPE '\\' OR album LIKE ?1 ESCAPE '\\'
                 ORDER BY play_count DESC, title COLLATE NOCASE ASC LIMIT 60",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![like], |r| {
                Ok(Track {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    album: r.get(3)?,
                    duration_seconds: r.get(4)?,
                    cover: self.fix_cover(r.get(5)?),
                    file_path: r.get(6)?,
                    folder_id: r.get(7)?,
                    is_online: false,
                    is_spotify: false,
                    is_download: false,
                    video_id: None,
                    source: Some("Local".into()),
                    format: r.get(8)?,
                    play_count: r.get(9)?,
                    added_at: r.get(10)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.flatten().collect())
    }

    pub fn toggle_favorite(&self, track: &Track) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let target_canon = canonical_track_key(&track.artist, &track.title);
        let target_vid = track.video_id.as_deref().filter(|v| !v.trim().is_empty());

        let mut matching_ids: Vec<String> = Vec::new();
        {
            let mut stmt = conn
                .prepare("SELECT track_id, title, artist, video_id FROM favorites")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                    ))
                })
                .map_err(|e| e.to_string())?;

            for (row_id, row_title, row_artist, row_vid) in rows.flatten() {
                let id_hit = row_id == track.id;
                let vid_hit = target_vid.is_some()
                    && (row_vid.as_deref() == target_vid || Some(row_id.as_str()) == target_vid);
                let canon_hit = !target_canon.is_empty()
                    && canonical_track_key(&row_artist, &row_title) == target_canon;
                if id_hit || vid_hit || canon_hit {
                    matching_ids.push(row_id);
                }
            }
        }

        if !matching_ids.is_empty() {
            for mid in matching_ids {
                conn.execute("DELETE FROM favorites WHERE track_id=?1", params![mid])
                    .map_err(|e| e.to_string())?;
            }
            Ok(false)
        } else {
            conn.execute(
                "INSERT OR REPLACE INTO favorites(track_id, title, artist, album, duration_seconds, cover, file_path, is_online, is_spotify, video_id, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    track.id,
                    track.title,
                    track.artist,
                    track.album,
                    track.duration_seconds,
                    track.cover,
                    track.file_path,
                    track.is_online as i64,
                    track.is_spotify as i64,
                    track.video_id,
                    track.source
                ],
            )
            .map_err(|e| e.to_string())?;
            Ok(true)
        }
    }

    pub fn list_favorites(&self) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT track_id, title, artist, album, duration_seconds, cover, file_path, is_online, is_spotify, video_id, source, added_at
                 FROM favorites ORDER BY added_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Track {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    album: r.get(3)?,
                    duration_seconds: r.get(4)?,
                    cover: self.fix_cover(r.get(5)?),
                    file_path: r.get(6)?,
                    folder_id: None,
                    is_online: r.get::<_, i64>(7)? != 0,
                    is_spotify: r.get::<_, i64>(8)? != 0,
                    is_download: false,
                    video_id: r.get(9)?,
                    source: r.get(10)?,
                    format: Some("AUDIO".into()),
                    play_count: 0,
                    added_at: r.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(rows.flatten().collect())
    }

    pub fn record_play(&self, track: &Track) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if !track.is_online {
            let _ = conn.execute(
                "UPDATE tracks SET play_count = play_count + 1 WHERE id=?1",
                params![track.id],
            );
        }
        conn.execute(
            "INSERT INTO history(track_id, title, artist, album, duration_seconds, cover, file_path, is_online, is_spotify, video_id, source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                track.id,
                track.title,
                track.artist,
                track.album,
                track.duration_seconds,
                track.cover,
                track.file_path,
                track.is_online as i64,
                track.is_spotify as i64,
                track.video_id,
                track.source
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_history(&self) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT track_id, title, artist, album, duration_seconds, cover, file_path, is_online, is_spotify, video_id, source, played_at
                 FROM history ORDER BY id DESC LIMIT 240",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Track {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    album: r.get(3)?,
                    duration_seconds: r.get(4)?,
                    cover: self.fix_cover(r.get(5)?),
                    file_path: r.get(6)?,
                    folder_id: None,
                    is_online: r.get::<_, i64>(7)? != 0,
                    is_spotify: r.get::<_, i64>(8)? != 0,
                    is_download: false,
                    video_id: r.get(9)?,
                    source: r.get(10)?,
                    format: Some("AUDIO".into()),
                    play_count: 0,
                    added_at: r.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?;

        // Deduplicar pistas equivalentes (ej. versión Spotify "- Remastered 2001" y YouTube Music "(Remastered 2001)")
        // conservando el orden de reproducción más reciente y enriqueciendo álbum/video_id real.
        let mut merged: Vec<Track> = Vec::new();
        let mut key_to_idx: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for t in rows.flatten() {
            let dedup_key = {
                let ck = canonical_track_key(&t.artist, &t.title);
                if !ck.is_empty() {
                    ck
                } else {
                    t.id.clone()
                }
            };
            if let Some(&idx) = key_to_idx.get(&dedup_key) {
                let existing = &mut merged[idx];
                if existing.video_id.is_none() && t.video_id.is_some() {
                    existing.video_id = t.video_id.clone();
                }
                if existing.cover.is_none() && t.cover.is_some() {
                    existing.cover = t.cover.clone();
                }
                if is_generic_album_name(&existing.album) && !is_generic_album_name(&t.album) {
                    existing.album = t.album.clone();
                }
                if existing.is_online && !t.is_online && t.file_path.as_deref().map(|p| Path::new(p).exists()).unwrap_or(false) {
                    existing.file_path = t.file_path.clone();
                    existing.is_online = false;
                    existing.source = t.source.clone();
                }
            } else {
                key_to_idx.insert(dedup_key, merged.len());
                merged.push(t);
                if merged.len() >= 80 {
                    break;
                }
            }
        }
        Ok(merged)
    }

    pub fn list_top_tracks(&self) -> Result<Vec<Track>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT track_id, title, artist, album, duration_seconds, cover, file_path, is_online, is_spotify, video_id, source, COUNT(*) as plays
                 FROM history GROUP BY track_id ORDER BY plays DESC LIMIT 150",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Track {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    album: r.get(3)?,
                    duration_seconds: r.get(4)?,
                    cover: self.fix_cover(r.get(5)?),
                    file_path: r.get(6)?,
                    folder_id: None,
                    is_online: r.get::<_, i64>(7)? != 0,
                    is_spotify: r.get::<_, i64>(8)? != 0,
                    is_download: false,
                    video_id: r.get(9)?,
                    source: r.get(10)?,
                    format: Some("AUDIO".into()),
                    play_count: r.get(11)?,
                    added_at: None,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut merged: Vec<Track> = Vec::new();
        let mut key_to_idx: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for t in rows.flatten() {
            let dedup_key = {
                let ck = canonical_track_key(&t.artist, &t.title);
                if !ck.is_empty() {
                    ck
                } else {
                    t.id.clone()
                }
            };
            if let Some(&idx) = key_to_idx.get(&dedup_key) {
                let existing = &mut merged[idx];
                existing.play_count += t.play_count;
                if existing.video_id.is_none() && t.video_id.is_some() {
                    existing.video_id = t.video_id.clone();
                }
                if existing.cover.is_none() && t.cover.is_some() {
                    existing.cover = t.cover.clone();
                }
                if is_generic_album_name(&existing.album) && !is_generic_album_name(&t.album) {
                    existing.album = t.album.clone();
                }
            } else {
                key_to_idx.insert(dedup_key, merged.len());
                merged.push(t);
            }
        }
        merged.sort_by(|a, b| b.play_count.cmp(&a.play_count));
        merged.truncate(50);
        Ok(merged)
    }

    pub fn save_download(
        &self,
        id: &str,
        title: &str,
        artist: &str,
        album: &str,
        duration_seconds: f64,
        cover: Option<&str>,
        file_path: &str,
        youtube_id: Option<&str>,
        format: &str,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let norm_key = normalize_key(artist, title);
        conn.execute(
            "INSERT OR REPLACE INTO downloads(id, title, artist, album, duration_seconds, cover, file_path, youtube_id, norm_key, format)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, title, artist, album, duration_seconds, cover, file_path, youtube_id, norm_key, format],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_downloads(&self) -> Result<Vec<Track>, String> {
        let mut list: Vec<Track> = {
            let conn = self.conn.lock().map_err(|e| e.to_string())?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, title, artist, album, duration_seconds, cover, file_path, youtube_id, format, downloaded_at
                     FROM downloads ORDER BY downloaded_at DESC",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(Track {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        artist: r.get(2)?,
                        album: r.get(3)?,
                        duration_seconds: r.get(4)?,
                        cover: self.fix_cover(r.get(5)?),
                        file_path: r.get(6)?,
                        folder_id: None,
                        is_online: false,
                        is_spotify: false,
                        is_download: true,
                        video_id: r.get(7)?,
                        source: Some("Offline".into()),
                        format: r.get(8)?,
                        play_count: 0,
                        added_at: r.get(9)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            rows.flatten()
                .filter(|t| t.file_path.as_deref().map(|p| Path::new(p).exists()).unwrap_or(false))
                .collect()
        };

        // SH-05: si alguna descarga previa quedó con duración 0 (--:--), leer la duración real del archivo y persistirla una vez.
        let mut repaired: Vec<(String, f64)> = Vec::new();
        for t in &mut list {
            if t.duration_seconds <= 0.5 {
                if let Some(ref fp) = t.file_path {
                    if let Ok(tagged) = lofty::probe::Probe::open(fp).and_then(|p| p.read()) {
                        use lofty::prelude::AudioFile;
                        let secs = tagged.properties().duration().as_secs_f64();
                        if secs > 0.5 {
                            t.duration_seconds = secs;
                            repaired.push((t.id.clone(), secs));
                        }
                    }
                }
            }
        }
        if !repaired.is_empty() {
            if let Ok(conn) = self.conn.lock() {
                for (id, secs) in repaired {
                    let _ = conn.execute(
                        "UPDATE downloads SET duration_seconds=?1 WHERE id=?2",
                        params![secs, id],
                    );
                }
            }
        }
        Ok(list)
    }

    pub fn find_local_download_meta(
        &self,
        artist: &str,
        title: &str,
        video_id: Option<&str>,
    ) -> Option<(String, String, Option<String>, Option<String>, f64)> {
        let conn = self.conn.lock().ok()?;
        let norm_key = normalize_key(artist, title);
        let canon_key = canonical_track_key(artist, title);
        if let Some(vid) = video_id {
            if !vid.is_empty() {
                if let Ok((fp, fmt, ytid, cov, dur)) = conn.query_row(
                    "SELECT file_path, format, youtube_id, cover, duration_seconds FROM downloads WHERE youtube_id=?1 LIMIT 1",
                    params![vid],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, Option<String>>(3)?,
                            r.get::<_, f64>(4).unwrap_or(0.0),
                        ))
                    },
                ) {
                    if Path::new(&fp).exists() {
                        return Some((fp, fmt, ytid, self.fix_cover(cov), dur));
                    }
                }
            }
        }
        if !norm_key.is_empty() {
            if let Ok((fp, fmt, ytid, cov, dur)) = conn.query_row(
                "SELECT file_path, format, youtube_id, cover, duration_seconds FROM downloads WHERE norm_key=?1 LIMIT 1",
                params![norm_key],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, f64>(4).unwrap_or(0.0),
                    ))
                },
            ) {
                if Path::new(&fp).exists() {
                    return Some((fp, fmt, ytid, self.fix_cover(cov), dur));
                }
            }
        }
        if !canon_key.is_empty() {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT title, artist, file_path, format, youtube_id, cover, duration_seconds FROM downloads",
            ) {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, f64>(6).unwrap_or(0.0),
                    ))
                }) {
                    for (t_title, t_artist, fp, fmt, ytid, cov, dur) in rows.flatten() {
                        if canonical_track_key(&t_artist, &t_title) == canon_key && Path::new(&fp).exists() {
                            return Some((fp, fmt, ytid, self.fix_cover(cov), dur));
                        }
                    }
                }
            }
        }
        None
    }

    pub fn find_local_download(&self, artist: &str, title: &str, video_id: Option<&str>) -> Option<(String, String, Option<String>)> {
        self.find_local_download_meta(artist, title, video_id)
            .map(|(fp, fmt, ytid, _, _)| (fp, fmt, ytid))
    }

    /// Limpia una sola vez el caché de resoluciones antiguas (v1) que pudieron guardar covers, sped-up o vídeos erróneos.
    fn migrate_yt_cache_v2(&self) {
        if self.get_setting("yt_resolver_cache_v2").is_some() {
            return;
        }
        let _ = self.clear_auto_resolved_cache();
        let _ = self.set_setting("yt_resolver_cache_v2", "1");
    }

    pub fn clear_auto_resolved_cache(&self) -> usize {
        let Ok(conn) = self.conn.lock() else {
            return 0;
        };
        conn.execute(
            "DELETE FROM resolved_yt_cache WHERE lookup_key NOT LIKE 'manual::%'",
            [],
        )
        .unwrap_or(0)
    }

    pub fn delete_cached_video_id(&self, lookup_key: &str) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute(
                "DELETE FROM resolved_yt_cache WHERE lookup_key=?1",
                params![lookup_key],
            );
        }
    }

    pub fn get_manual_video_override(&self, track: &Track) -> Option<(String, String, String, String)> {
        let canon = canonical_track_key(&track.artist, &track.title);
        if !canon.is_empty() {
            if let Some(hit) = self.get_cached_video_id(&format!("manual::{canon}")) {
                return Some(hit);
            }
        }
        if !track.id.trim().is_empty() {
            if let Some(hit) = self.get_cached_video_id(&format!("manual_id::{}", track.id)) {
                return Some(hit);
            }
        }
        None
    }

    pub fn save_manual_video_override(
        &self,
        track: &Track,
        video_id: &str,
        title: &str,
        artist: &str,
        source: &str,
    ) {
        let canon = canonical_track_key(&track.artist, &track.title);
        let norm = normalize_key(&track.artist, &track.title);
        if !canon.is_empty() {
            self.save_cached_video_id(&format!("manual::{canon}"), video_id, title, artist, source);
            self.save_cached_video_id(&canon, video_id, title, artist, source);
        }
        if !track.id.trim().is_empty() {
            self.save_cached_video_id(&format!("manual_id::{}", track.id), video_id, title, artist, source);
        }
        if !norm.is_empty() {
            self.save_cached_video_id(&norm, video_id, title, artist, source);
        }
    }

    pub fn delete_track_cache_entries(&self, track: &Track) {
        let canon = canonical_track_key(&track.artist, &track.title);
        let norm = normalize_key(&track.artist, &track.title);
        if !canon.is_empty() {
            self.delete_cached_video_id(&format!("manual::{canon}"));
            self.delete_cached_video_id(&canon);
        }
        if !track.id.trim().is_empty() {
            self.delete_cached_video_id(&format!("manual_id::{}", track.id));
            self.delete_cached_video_id(&format!("dead_id::{}", track.id));
        }
        if let Some(vid) = &track.video_id {
            if !vid.trim().is_empty() {
                self.delete_cached_video_id(&format!("dead_id::{vid}"));
            }
        }
        if !norm.is_empty() {
            self.delete_cached_video_id(&norm);
        }
    }

    pub fn get_cached_video_id(&self, lookup_key: &str) -> Option<(String, String, String, String)> {
        let conn = self.conn.lock().ok()?;
        conn.query_row(
            "SELECT video_id, COALESCE(title,''), COALESCE(artist,''), COALESCE(source,'YouTube Music')
             FROM resolved_yt_cache WHERE lookup_key=?1",
            params![lookup_key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok()
    }

    pub fn save_cached_video_id(
        &self,
        lookup_key: &str,
        video_id: &str,
        title: &str,
        artist: &str,
        source: &str,
    ) {
        if let Ok(conn) = self.conn.lock() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let _ = conn.execute(
                "INSERT OR REPLACE INTO resolved_yt_cache(lookup_key, video_id, title, artist, source, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![lookup_key, video_id, title, artist, source, now],
            );
        }
    }

    pub fn get_cached_lyrics_translation(&self, cache_key: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        conn.query_row(
            "SELECT payload_json FROM lyrics_translations_cache WHERE cache_key=?1",
            params![cache_key],
            |r| r.get(0),
        )
        .ok()
    }

    pub fn save_cached_lyrics_translation(
        &self,
        cache_key: &str,
        source_lang: &str,
        target_lang: &str,
        payload_json: &str,
    ) {
        if let Ok(conn) = self.conn.lock() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let _ = conn.execute(
                "INSERT OR REPLACE INTO lyrics_translations_cache(cache_key, source_lang, target_lang, payload_json, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![cache_key, source_lang, target_lang, payload_json, now],
            );
        }
    }

    pub fn find_file_path_by_id(&self, id: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        if let Ok(fp) = conn.query_row(
            "SELECT file_path FROM tracks WHERE id=?1 LIMIT 1",
            params![id],
            |r| r.get::<_, String>(0),
        ) {
            if Path::new(&fp).exists() {
                return Some(fp);
            }
        }
        if let Ok(fp) = conn.query_row(
            "SELECT file_path FROM downloads WHERE id=?1 LIMIT 1",
            params![id],
            |r| r.get::<_, String>(0),
        ) {
            if Path::new(&fp).exists() {
                return Some(fp);
            }
        }
        if let Ok(Some(fp)) = conn.query_row(
            "SELECT file_path FROM favorites WHERE track_id=?1 LIMIT 1",
            params![id],
            |r| r.get::<_, Option<String>>(0),
        ) {
            if Path::new(&fp).exists() {
                return Some(fp);
            }
        }
        None
    }

    pub fn list_favorite_ids(&self) -> Vec<String> {
        let Ok(conn) = self.conn.lock() else {
            return vec![];
        };
        let Ok(mut stmt) = conn.prepare("SELECT track_id FROM favorites ORDER BY added_at DESC") else {
            return vec![];
        };
        stmt.query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn counts(&self) -> (i64, i64, i64) {
        let conn = match self.conn.lock() {
            Ok(c) => c,
            Err(_) => return (0, 0, 0),
        };
        let local: i64 = conn.query_row("SELECT COUNT(*) FROM tracks", [], |r| r.get(0)).unwrap_or(0);
        let dls: i64 = conn.query_row("SELECT COUNT(*) FROM downloads", [], |r| r.get(0)).unwrap_or(0);
        let vids: i64 = conn.query_row("SELECT COUNT(*) FROM resolved_yt_cache", [], |r| r.get(0)).unwrap_or(0);
        (local, dls, vids)
    }
}

fn is_generic_album_name(album: &str) -> bool {
    let a = album.trim().to_lowercase();
    a.is_empty()
        || a == "descubrimiento semanal"
        || a == "discover weekly"
        || a == "youtube music"
        || a == "youtube"
        || a == "sencillo"
        || a == "single"
        || a == "—"
}

fn contains_musical_variant_word(lower: &str) -> bool {
    let padded = format!(
        " {} ",
        lower
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    );
    for w in [
        "live",
        "demo",
        "acoustic",
        "acustico",
        "unplugged",
        "remix",
        "cover",
        "sped",
        "speed",
        "slowed",
        "nightcore",
        "daycore",
        "instrumental",
        "karaoke",
        "acapella",
        "backing",
        "muted",
        "parody",
        "reprise",
        "part",
        "pt",
        "japanese",
        "spanish",
        "english",
    ] {
        if padded.contains(&format!(" {w} ")) {
            return true;
        }
    }
    false
}

fn is_edition_noise_segment(seg: &str) -> bool {
    let lower = seg.trim().to_lowercase();
    if lower.is_empty() || contains_musical_variant_word(&lower) {
        return false;
    }
    // Año de 4 dígitos puro (ej. "(2008)")
    if lower.len() == 4 && lower.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    for kw in [
        "remaster",
        "deluxe",
        "bonus",
        "single version",
        "album version",
        "radio edit",
        "explicit",
        "clean",
        "mono",
        "stereo",
        "feat.",
        "feat ",
        "ft.",
        "ft ",
        "con ",
        "with ",
        "official",
        "audio",
        "video",
        "lyric",
        "mv",
        "hd",
        "4k",
        "visualizer",
        "anniversary",
        "reissue",
        "expanded",
        "digital",
        "original mix",
        "edit",
        "version",
    ] {
        if lower.contains(kw) {
            return true;
        }
    }
    false
}

/// Elimina sufijos de edición/remasterización y créditos `(feat. ...)` / `(con ...)` para comparar
/// títulos equivalentes entre Spotify y YouTube Music, conservando variantes musicales reales
/// como `(Live)`, `(Demo)`, `(Acoustic)`, `(Remix)` o `(Cover)`.
pub fn strip_edition_tags(title: &str) -> String {
    let mut s = title.replace('\u{a0}', " ").trim().to_string();
    if s.is_empty() {
        return s;
    }

    // 1. Quitar bloques (...) y [...] cuyo contenido sea ruido de edición/remaster/feat
    for (open, close) in [('(', ')'), ('[', ']'), ('【', '】')] {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == open {
                let mut inner = String::new();
                let mut closed = false;
                for c2 in chars.by_ref() {
                    if c2 == close {
                        closed = true;
                        break;
                    }
                    inner.push(c2);
                }
                if closed && is_edition_noise_segment(&inner) {
                    out.push(' ');
                } else {
                    out.push(open);
                    out.push_str(&inner);
                    if closed {
                        out.push(close);
                    }
                }
            } else {
                out.push(ch);
            }
        }
        s = out;
    }

    // 2. Quitar sufijo final tras " - " / " – " / " — " si es ruido de remaster/edición (formato típico de Spotify)
    for sep in [" - ", " – ", " — "] {
        if let Some(idx) = s.rfind(sep) {
            let head = s[..idx].trim();
            let tail = s[idx + sep.len()..].trim();
            if !head.is_empty() && is_edition_noise_segment(tail) {
                s = head.to_string();
            }
        }
    }

    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Extrae el artista principal normalizado para comparaciones canónicas (une "A, B" y "A y B").
pub fn primary_artist_clean(artist: &str) -> String {
    let cleaned = artist.replace('\u{a0}', " ");
    let mut best = cleaned.trim();
    for sep in [",", ";", " feat.", " feat ", " ft.", " ft ", " y ", " con "] {
        let low = best.to_lowercase();
        if let Some(idx) = low.find(sep) {
            let candidate = best[..idx].trim();
            if !candidate.is_empty() {
                best = candidate;
            }
        }
    }
    best.trim().to_string()
}

/// Clave canónica de canción: unifica formato Spotify ("Song - Remastered 2001") con
/// YouTube Music ("Song (Remastered 2001)") para Historial, Favoritos y Caché.
pub fn canonical_track_key(artist: &str, title: &str) -> String {
    let base_title = strip_edition_tags(title);
    let primary_art = primary_artist_clean(artist);
    let clean = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let a = clean(&primary_art);
    let t = clean(&base_title);
    if t.is_empty() {
        return String::new();
    }
    format!("{a}::{t}")
}

pub fn normalize_key(artist: &str, title: &str) -> String {
    let clean = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!("{}::{}", clean(artist), clean(title))
}

fn sanitize_region_code(raw: &str) -> String {
    let letters: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    if letters.len() == 2 {
        letters
    } else {
        "US".into()
    }
}

fn sanitize_lyrics_lang(raw: &str) -> String {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() || trimmed == "auto" {
        return "auto".into();
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_alphabetic() || *c == '-')
        .take(5)
        .collect();
    if clean.len() >= 2 {
        clean
    } else {
        "auto".into()
    }
}

fn sanitize_ui_lang(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "es" => "es".into(),
        "en" => "en".into(),
        _ => "auto".into(),
    }
}

fn parse_aura_duration(raw: &str) -> f64 {
    let s = raw.trim();
    if s.is_empty() {
        return 0.0;
    }
    if let Ok(sec) = s.parse::<f64>() {
        return sec;
    }
    let parts: Vec<f64> = s.split(':').filter_map(|p| p.trim().parse().ok()).collect();
    match parts.as_slice() {
        [m, sec] => m * 60.0 + sec,
        [h, m, sec] => h * 3600.0 + m * 60.0 + sec,
        _ => 0.0,
    }
}

/// Escapa caracteres comodín de SQLite LIKE (`\`, `%`, `_`) para búsquedas literales exactas (SH-09).
pub fn escape_sqlite_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 4);
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_local(id: &str, title: &str, artist: &str, album: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_seconds: 180.0,
            cover: None,
            file_path: Some(format!("/music/{id}.mp3")),
            folder_id: Some(1),
            is_online: false,
            is_spotify: false,
            is_download: false,
            video_id: None,
            source: Some("Local".into()),
            format: Some("MP3".into()),
            play_count: 0,
            added_at: None,
        }
    }

    #[test]
    fn test_literal_like_search_escapes_percent_underscore_and_backslash() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_tracks_batch(&[
            mk_local("t1", "Everybody's Falling In Love", "Yr Friends", "Demo"),
            mk_local("t2", "100% Pure Love", "Crystal Waters", "Storyteller"),
            mk_local("t3", "track_01_demo", "a_b", "Sessions"),
            mk_local("t4", r"Back\Slash", "Pathfinder", "Dirs"),
            mk_local("t5", "夜明け (Yoake)", "Mei Semones", "Animaru"),
        ])
        .unwrap();

        // '%' debe coincidir SOLO con títulos que contienen literalmente '%'
        let pct = db.search_local_tracks("%").unwrap();
        assert_eq!(pct.len(), 1);
        assert_eq!(pct[0].id, "t2");

        // '_' debe coincidir SOLO con títulos/artistas que contienen literalmente '_'
        let und = db.search_local_tracks("_").unwrap();
        assert_eq!(und.len(), 1);
        assert_eq!(und[0].id, "t3");

        // '100%' y 'a_b' y '\' literales
        assert_eq!(db.search_local_tracks("100%").unwrap().len(), 1);
        assert_eq!(db.search_local_tracks("a_b").unwrap().len(), 1);
        assert_eq!(db.search_local_tracks(r"\").unwrap().len(), 1);

        // Búsqueda Unicode legítima intacta
        let jp = db.search_local_tracks("夜明け").unwrap();
        assert_eq!(jp.len(), 1);
        assert_eq!(jp[0].id, "t5");

        // Consulta vacía / inexistente devuelve 0
        assert!(db.search_local_tracks("   ").unwrap().is_empty());
        assert!(db.search_local_tracks("zzqnoexiste_9f8k4_!!").unwrap().is_empty());
    }

    #[test]
    fn test_background_server_preferences_and_startup_command() {
        let db = Database::open_in_memory().unwrap();
        // Por defecto el servidor en segundo plano en bandeja está activado
        assert!(db.is_background_server_enabled());
        assert!(db.get_user_preferences().background_server_enabled);

        // Desactivar y verificar persistencia
        let prefs = db
            .save_user_preferences("", "US", "auto", "es", Some(false), None)
            .unwrap();
        assert!(!prefs.background_server_enabled);
        assert!(!db.is_background_server_enabled());

        // Guardar otras preferencias sin pasar Some(bg) NO sobrescribe el valor previo
        let prefs2 = db
            .save_user_preferences("", "MX", "en", "en", None, None)
            .unwrap();
        assert!(!prefs2.background_server_enabled);
        assert_eq!(prefs2.youtube_region, "MX");

        // Reactivar
        let prefs3 = db
            .save_user_preferences("", "US", "auto", "auto", Some(true), None)
            .unwrap();
        assert!(prefs3.background_server_enabled);

        let cmd = build_windows_startup_command(Path::new(r"C:\Program Files\SolarHaze\SolarHaze.exe"));
        assert_eq!(cmd, "\"C:\\Program Files\\SolarHaze\\SolarHaze.exe\" --background");
    }
}

pub fn build_windows_startup_command(exe_path: &Path) -> String {
    let clean = exe_path.to_string_lossy().replace('"', "");
    format!("\"{clean}\" --background")
}

#[cfg(windows)]
pub fn is_windows_startup_enabled() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

    let mut cb_data: u32 = 0;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            w!("SolarHaze"),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut cb_data),
        )
    };
    status == ERROR_SUCCESS && cb_data > 2
}

#[cfg(not(windows))]
pub fn is_windows_startup_enabled() -> bool {
    false
}

#[cfg(windows)]
pub fn set_windows_startup_enabled(enabled: bool) -> Result<bool, String> {
    use windows::core::w;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    let mut hkey = HKEY::default();
    let open_status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
    };
    if open_status != ERROR_SUCCESS {
        return Err(format!(
            "No se pudo abrir la clave de inicio de Windows (código {})",
            open_status.0
        ));
    }

    let op_res = if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("No se pudo ubicar SolarHaze.exe: {e}"))?;
        let cmd = build_windows_startup_command(&exe);
        let wide_bytes: Vec<u8> = cmd
            .encode_utf16()
            .chain(std::iter::once(0u16))
            .flat_map(|u| u.to_le_bytes())
            .collect();
        let st = unsafe {
            RegSetValueExW(
                hkey,
                w!("SolarHaze"),
                Some(0),
                REG_SZ,
                Some(&wide_bytes),
            )
        };
        if st == ERROR_SUCCESS {
            Ok(true)
        } else {
            Err(format!("No se pudo registrar el arranque con Windows (código {})", st.0))
        }
    } else {
        let st = unsafe { RegDeleteValueW(hkey, w!("SolarHaze")) };
        if st == ERROR_SUCCESS || st == ERROR_FILE_NOT_FOUND {
            Ok(false)
        } else {
            Err(format!("No se pudo quitar el arranque con Windows (código {})", st.0))
        }
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    op_res
}

#[cfg(not(windows))]
pub fn set_windows_startup_enabled(_enabled: bool) -> Result<bool, String> {
    Ok(false)
}
