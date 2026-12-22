use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_RAM_LOGS: usize = 250;
const MAX_LOG_FILE_BYTES: u64 = 2 * 1024 * 1024; // 2 MB antes de rotar a .log.1

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: u64,
    pub timestamp: String,
    pub level: String,
    pub module: String,
    pub message: String,
    pub details: Option<String>,
}

pub struct DiagLogger {
    entries: Mutex<VecDeque<LogEntry>>,
    /// Serializa todas las escrituras, limpiezas y rotaciones en disco para evitar líneas entremezcladas (SH-03).
    file_lock: Mutex<()>,
    seq: AtomicU64,
    pub log_path: PathBuf,
}

impl DiagLogger {
    pub fn new(data_dir: &std::path::Path) -> Self {
        let log_path = data_dir.join("solarhaze-diagnostics.log");
        let logger = Self {
            entries: Mutex::new(VecDeque::with_capacity(MAX_RAM_LOGS)),
            file_lock: Mutex::new(()),
            seq: AtomicU64::new(1),
            log_path,
        };
        logger.rotate_if_oversized_locked();
        logger.log("INFO", "core", "SolarHaze iniciado — registro interno activo", None);
        logger
    }

    fn rotate_if_oversized_locked(&self) {
        let Ok(_fg) = self.file_lock.lock() else {
            return;
        };
        self.rotate_unlocked();
    }

    fn rotate_unlocked(&self) {
        if let Ok(meta) = std::fs::metadata(&self.log_path) {
            if meta.len() >= MAX_LOG_FILE_BYTES {
                let backup = self.log_path.with_extension("log.1");
                let _ = std::fs::remove_file(&backup);
                let _ = std::fs::rename(&self.log_path, &backup);
            }
        }
    }

    pub fn log(&self, level: &str, module: &str, message: &str, details: Option<String>) {
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let ts = format_utc_iso();
        let lvl = level.trim().to_uppercase();
        let clean_msg = message.replace(['\r', '\n'], " ");
        let clean_det = details.map(|d| d.replace(['\r', '\n'], " "));

        let entry = LogEntry {
            id,
            timestamp: ts.clone(),
            level: lvl.clone(),
            module: module.to_string(),
            message: clean_msg.clone(),
            details: clean_det.clone(),
        };

        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= MAX_RAM_LOGS {
                guard.pop_front();
            }
            guard.push_back(entry);
        }

        let det_suffix = clean_det
            .as_deref()
            .filter(|d| !d.is_empty())
            .map(|d| format!(" | {d}"))
            .unwrap_or_default();
        let full_line = format!("[{ts}] [#{id}] [{lvl}] [{module}] {clean_msg}{det_suffix}\n");

        if let Ok(_fg) = self.file_lock.lock() {
            self.rotate_unlocked();
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.log_path)
            {
                let _ = file.write_all(full_line.as_bytes());
            }
        }
    }

    pub fn info(&self, module: &str, msg: &str) {
        self.log("INFO", module, msg, None);
    }

    pub fn warn(&self, module: &str, msg: &str, details: Option<String>) {
        self.log("WARN", module, msg, details);
    }

    pub fn error(&self, module: &str, msg: &str, details: Option<String>) {
        self.log("ERROR", module, msg, details);
    }

    pub fn list(&self) -> Vec<LogEntry> {
        self.entries
            .lock()
            .map(|g| g.iter().rev().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.entries.lock() {
            g.clear();
        }
        if let Ok(_fg) = self.file_lock.lock() {
            let _ = std::fs::write(&self.log_path, "");
        }
    }
}

/// Formatea fecha y hora UTC completa ISO-8601 (`YYYY-MM-DD HH:MM:SS UTC`) sin dependencias externas.
fn format_utc_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days_since_epoch = (secs / 86_400) as i64;
    let day_secs = secs % 86_400;
    let h = day_secs / 3600;
    let m = (day_secs % 3600) / 60;
    let s = day_secs % 60;

    // Algoritmo civil_from_days (Howard Hinnant) para calendario gregoriano exacto
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = y + if mo <= 2 { 1 } else { 0 };
    format!("{yr:04}-{mo:02}-{d:02} {h:02}:{m:02}:{s:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::Arc;

    #[test]
    fn test_concurrent_logger_writes_are_atomic_and_uncorrupted() {
        let dir = std::env::temp_dir().join(format!(
            "solarhaze_logger_stress_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let logger = Arc::new(DiagLogger::new(&dir));
        logger.clear();

        let mut handles = Vec::new();
        for tid in 0..8 {
            let l = logger.clone();
            handles.push(std::thread::spawn(move || {
                for i in 0..100 {
                    l.log(
                        "INFO",
                        "stream",
                        &format!("thread={tid} seq={i} \"MIRACLE\" - THE DO DO DO's"),
                        Some(format!("req=r-{tid}-{i}")),
                    );
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }

        let content = std::fs::read_to_string(&logger.log_path).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 800, "Must write exactly 800 intact lines across 8 threads");

        let mut seen_ids = HashSet::new();
        for line in &lines {
            assert!(line.starts_with('[') && line.contains(" UTC] [#"), "Corrupted prefix: {line}");
            assert!(line.contains("] [INFO] [stream] thread="), "Corrupted middle: {line}");
            assert!(line.contains(" | req=r-"), "Corrupted suffix: {line}");
            // Verify unique monotonic event ID on every single line
            let after_hash = line.split("[#").nth(1).unwrap();
            let id_str = after_hash.split(']').next().unwrap();
            let id_num: u64 = id_str.parse().expect("valid numeric event id");
            assert!(seen_ids.insert(id_num), "Duplicate log event id {id_num}");
            // Must never contain interleaved double brackets like [[
            assert!(!line.starts_with("[["), "Interleaved brackets found: {line}");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
