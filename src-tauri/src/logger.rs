use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

#[derive(Clone)]
pub struct AppLogger {
    directory: PathBuf,
    file_path: PathBuf,
}

impl AppLogger {
    pub fn new(directory: &Path) -> Self {
        let directory = directory.to_path_buf();
        let file_path = directory.join("launcher.log");
        Self {
            directory,
            file_path,
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn ensure_directory(&self) -> Result<(), String> {
        fs::create_dir_all(&self.directory).map_err(|error| error.to_string())?;
        #[cfg(unix)]
        fs::set_permissions(&self.directory, fs::Permissions::from_mode(0o700))
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn log(&self, level: &str, message: &str, detail: Option<&str>) {
        if self.ensure_directory().is_err() {
            return;
        }
        let timestamp = singapore_timestamp();
        let suffix = detail.map(|value| format!(" {value}")).unwrap_or_default();
        let line = redact_sensitive(&format!("{timestamp} [{level}] {message}{suffix}\n"));
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        options.mode(0o600);
        if let Ok(mut file) = options.open(&self.file_path) {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

fn singapore_timestamp() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format_singapore_timestamp(duration.as_secs(), duration.subsec_millis())
}

fn format_singapore_timestamp(unix_secs: u64, millis: u32) -> String {
    let local = unix_secs + 8 * 3600;
    let days = (local / 86_400) as i64;
    let tod = local % 86_400;
    let hour = tod / 3600;
    let minute = (tod % 3600) / 60;
    let second = tod % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{millis:03} +08")
}

// Howard Hinnant's civil-from-days algorithm, Unix epoch based.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year as i32, month as u32, day as u32)
}

fn redact_sensitive(input: &str) -> String {
    static PATTERNS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        vec![
            (
                Regex::new(r"(?i)\b(authorization)\b\s*[:=]\s*(?:Bearer\s+)?[^\s,;]+").unwrap(),
                "$1=[REDACTED]",
            ),
            (
                Regex::new(
                    r"(?i)\b(cookie|set-cookie|openai[_-]?token|api[_-]?key)\b\s*[:=]\s*[^\s,;]+",
                )
                .unwrap(),
                "$1=[REDACTED]",
            ),
            (
                Regex::new(r"(?i)\b(Bearer)\s+[A-Za-z0-9._~+/=-]+").unwrap(),
                "$1 [REDACTED]",
            ),
            (
                Regex::new(r"(?i)\b(https?|socks5h?)://([^/\s:@]+):([^@\s/]+)@").unwrap(),
                "$1://[REDACTED]@",
            ),
            (
                Regex::new(r"\bsk-[A-Za-z0-9_-]{12,}\b").unwrap(),
                "[REDACTED_TOKEN]",
            ),
        ]
    });
    patterns
        .iter()
        .fold(input.to_owned(), |value, (regex, replacement)| {
            regex.replace_all(&value, *replacement).into_owned()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_credentials() {
        let result = redact_sensitive(
            "Authorization: Bearer secret Cookie=session socks5://u:p@localhost sk-abcdefghijklmnop",
        );
        assert!(!result.contains("secret"));
        assert!(!result.contains("session"));
        assert!(!result.contains("abcdefghijklmnop"));
        assert!(result.contains("[REDACTED]"));
    }

    #[test]
    fn formats_singapore_timestamps() {
        assert_eq!(
            format_singapore_timestamp(0, 0),
            "1970-01-01 08:00:00.000 +08"
        );
        assert_eq!(
            format_singapore_timestamp(1_797_984_000, 12),
            "2026-12-23 08:00:00.012 +08"
        );
    }
}
