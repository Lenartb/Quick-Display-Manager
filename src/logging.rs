//! Minimal file logger with size-based rotation.
//!
//! The utility usually runs without a console and is meant to keep running for weeks, so
//! the log is capped at 1 MiB: when it is full it is moved to `<name>.log.old` and a fresh
//! file is started. Rotation happens on write, not only at startup, so a long-running
//! instance cannot grow the file without bound.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::paths;

/// Rotate when the file would grow past this size.
const MAX_BYTES: u64 = 1024 * 1024;

struct LogFile {
    file: Option<File>,
    path: PathBuf,
    size: u64,
}

struct FileLogger {
    inner: Mutex<LogFile>,
}

fn open_append(path: &Path) -> (Option<File>, u64) {
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(file) => {
            let size = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
            (Some(file), size)
        }
        Err(_) => (None, 0),
    }
}

/// Would appending `incoming` bytes push the file past the limit?
fn should_rotate(size: u64, incoming: u64) -> bool {
    size.saturating_add(incoming) > MAX_BYTES
}

/// Close the current file, move it aside and start a new one.
fn rotate(inner: &mut LogFile) {
    inner.file = None;
    let Some(name) = inner.path.file_name() else {
        return;
    };
    let backup = inner
        .path
        .with_file_name(format!("{}.old", name.to_string_lossy()));
    let _ = fs::remove_file(&backup);
    let _ = fs::rename(&inner.path, &backup);
    let (file, size) = open_append(&inner.path);
    inner.file = file;
    inner.size = size;
}

impl Log for FileLogger {
    fn enabled(&self, _metadata: &Metadata) -> bool {
        true
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = match record.level() {
            Level::Error => "ERROR",
            Level::Warn => "WARN ",
            Level::Info => "INFO ",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        };
        let line = format!(
            "{} {level} {}: {}\n",
            timestamp_now(),
            record.target(),
            record.args()
        );

        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if inner.file.is_none() {
            let (file, size) = open_append(&inner.path);
            inner.file = file;
            inner.size = size;
        }
        if should_rotate(inner.size, line.len() as u64) {
            rotate(&mut inner);
        }
        if let Some(file) = inner.file.as_mut() {
            if file.write_all(line.as_bytes()).is_ok() {
                let _ = file.flush();
                inner.size = inner.size.saturating_add(line.len() as u64);
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(file) = inner.file.as_mut() {
                let _ = file.flush();
            }
        }
    }
}

/// Install the logger, writing to `path`. Returns the path on success.
pub fn init(path: Option<&Path>) -> Option<PathBuf> {
    let path = path.map(PathBuf::from).unwrap_or_else(paths::log_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let (file, size) = open_append(&path);
    let file = file?;

    let logger = Box::new(FileLogger {
        inner: Mutex::new(LogFile {
            file: Some(file),
            path: path.clone(),
            size,
        }),
    });
    if log::set_boxed_logger(logger).is_err() {
        return None;
    }
    // Debug build keeps a verbose log; release builds stay quiet.
    log::set_max_level(if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    });
    log::info!(
        "--- {} {} starting ({}) ---",
        crate::APP_TITLE,
        crate::VERSION,
        std::env::consts::OS
    );
    Some(path)
}

/// `2026-11-16 09:41:12 UTC`, without pulling in a date library.
fn timestamp_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0) as i64;
    let (year, month, day) = civil_from_days(secs / 86_400);
    let rem = secs % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Howard Hinnant's days-to-civil conversion.
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
        assert_eq!(civil_from_days(19_725), (2024, 1, 3));
    }

    #[test]
    fn rotation_decision_uses_the_file_size() {
        assert!(!should_rotate(MAX_BYTES - 10, 5));
        assert!(should_rotate(MAX_BYTES - 10, 11));
        assert!(should_rotate(MAX_BYTES + 1, 1));
        assert!(should_rotate(u64::MAX, 1), "overflow-safe");
    }

    #[test]
    fn rotation_moves_the_file_and_starts_a_new_one() {
        let dir = std::env::temp_dir().join(format!("qdm-log-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.log");
        fs::write(&path, vec![b'x'; 2048]).unwrap();

        let (file, size) = open_append(&path);
        let mut inner = LogFile {
            file,
            path: path.clone(),
            size,
        };
        rotate(&mut inner);

        let backup = dir.join("test.log.old");
        assert!(backup.is_file(), "old log exists");
        assert_eq!(fs::metadata(&backup).unwrap().len(), 2048);
        assert!(path.is_file(), "a new log was created");
        assert_eq!(inner.size, 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
