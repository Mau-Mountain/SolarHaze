use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_RAM_LOGS: usize = 250;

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
    seq: AtomicU64,
    pub log_path: PathBuf,
}

impl DiagLogger {
    pub fn new(data_dir: &std::path::Path) -> Self {
        let log_path = data_dir.join("solarhaze-diagnostics.log");
        // Si el archivo supera 1 MB, truncarlo suavemente al arrancar
        if let Ok(meta) = std::fs::metadata(&log_path) {
            if meta.len() > 1_048_576 {
                let _ = std::fs::write(&log_path, "");
            }
        }
        let logger = Self {
            entries: Mutex::new(VecDeque::with_capacity(MAX_RAM_LOGS)),
            seq: AtomicU64::new(1),
            log_path,
        };
        logger.log("INFO", "core", "SolarHaze iniciado — registro interno activo", None);
        logger
    }

    pub fn log(&self, level: &str, module: &str, message: &str, details: Option<String>) {
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let ts = format_utc_hms();
        let entry = LogEntry {
            id,
            timestamp: ts.clone(),
            level: level.to_uppercase(),
            module: module.to_string(),
            message: message.to_string(),
            details: details.clone(),
        };

        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= MAX_RAM_LOGS {
                guard.pop_front();
            }
            guard.push_back(entry);
        }

        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let det = details
                .as_deref()
                .map(|d| format!(" | {d}"))
                .unwrap_or_default();
            let _ = writeln!(file, "[{ts}] [{level}] [{module}] {message}{det}");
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
        let _ = std::fs::write(&self.log_path, "");
    }
}

fn format_utc_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let day_secs = secs % 86400;
    let h = day_secs / 3600;
    let m = (day_secs % 3600) / 60;
    let s = day_secs % 60;
    format!("{h:02}:{m:02}:{s:02} UTC")
}
