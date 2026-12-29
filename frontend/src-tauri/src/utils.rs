pub(crate) const MAX_LOG_RECORD_CHARS: usize = 4_096;

struct CappedLogLine {
    value: String,
    chars: usize,
    max_chars: usize,
    truncated: bool,
}
impl CappedLogLine {
    fn new(max_chars: usize) -> Self {
        Self {
            value: String::new(),
            chars: 0,
            max_chars,
            truncated: false,
        }
    }

    fn finish(mut self) -> String {
        if self.truncated {
            self.value.push('…');
        }
        self.value
    }
}

impl std::fmt::Write for CappedLogLine {
    fn write_str(&mut self, value: &str) -> std::fmt::Result {
        for character in value.chars() {
            if self.chars == self.max_chars {
                self.truncated = true;
                break;
            }
            self.value
                .push(if character.is_control() { ' ' } else { character });
            self.chars += 1;
        }
        Ok(())
    }
}

pub(crate) fn bounded_log_line(arguments: std::fmt::Arguments<'_>) -> String {
    let mut line = CappedLogLine::new(MAX_LOG_RECORD_CHARS);
    let _ = std::fmt::write(&mut line, arguments);
    line.finish()
}

/// The home folder carries the name of the user: the log says "~" instead.
pub(crate) fn without_home(line: String, home: Option<&str>) -> String {
    match home {
        Some(home) if home.len() > 3 && line.contains(home) => line.replace(home, "~"),
        _ => line,
    }
}

/// Read once: the log is written from every thread.
pub(crate) fn home_for_log() -> Option<&'static str> {
    static HOME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    HOME.get_or_init(|| dirs::home_dir().map(|path| path.to_string_lossy().into_owned())).as_deref()
}

pub(crate) fn url_origin_for_log(raw: &str) -> String {
    let Ok(url) = url::Url::parse(raw) else {
        return "<invalid-url>".to_string();
    };
    let Some(host) = url.host_str() else {
        return "<invalid-url>".to_string();
    };

    match url.port() {
        Some(port) => format!("{}://{}:{}", url.scheme(), host, port),
        None => format!("{}://{}", url.scheme(), host),
    }
}

#[cfg(test)]
mod tests {
    use super::{bounded_log_line, url_origin_for_log, without_home, MAX_LOG_RECORD_CHARS};

    #[test]
    fn logging_helpers_bound_content_and_strip_url_secrets() {
        assert_eq!(
            url_origin_for_log("https://user:secret@example.com:8443/path?token=secret#fragment"),
            "https://example.com:8443"
        );
        assert_eq!(url_origin_for_log("mailto:person@example.com"), "<invalid-url>");
        assert_eq!(bounded_log_line(format_args!("a\r\nb")), "a  b");

        let endpoint = "https://user:ENDPOINT_SECRET@example.com/path?token=QUERY_SECRET";
        let line = bounded_log_line(format_args!(
            "endpoint_origin={}, response_bytes={}, meeting_name_configured={}",
            url_origin_for_log(endpoint),
            "REMOTE_BODY_SECRET".len(),
            Some("MEETING_TITLE_SECRET").is_some()
        ));
        for marker in [
            "ENDPOINT_SECRET",
            "QUERY_SECRET",
            "REMOTE_BODY_SECRET",
            "MEETING_TITLE_SECRET",
        ] {
            assert!(!line.contains(marker));
        }

        let oversized = "x".repeat(10_000_001);
        let line = bounded_log_line(format_args!("{}\r\n", oversized));
        assert_eq!(line.chars().count(), MAX_LOG_RECORD_CHARS + 1);
        assert!(line.ends_with('…'));
    }

    #[test]
    fn the_log_does_not_carry_the_user_folder() {
        let line = "Path: /Users/ana/Library/x and /Users/ana/y".to_string();
        assert_eq!(without_home(line, Some("/Users/ana")), "Path: ~/Library/x and ~/y");
        assert_eq!(without_home("a/b".to_string(), Some("/")), "a/b");
        assert_eq!(without_home("a".to_string(), None), "a");
    }

}

/// Opens macOS System Settings to a specific privacy preference pane
#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn open_system_settings(preference_pane: String) -> Result<(), String> {
    use std::process::Command;

    // Construct the URL for System Settings
    let url = format!("x-apple.systempreferences:com.apple.preference.security?{}", preference_pane);

    // Use the 'open' command on macOS to open the URL
    Command::new("open")
        .arg(&url)
        .spawn()
        .map_err(|e| format!("Failed to open system settings: {}", e))?;

    Ok(())
}
