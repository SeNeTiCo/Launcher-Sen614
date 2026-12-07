use crate::services::storage::ConfigStore;
use regex::{Captures, Regex};
use std::{
    io::{self, Write},
    path::Path,
};

// Bound memory even if a runtime prints a huge record without a newline.
const MAX_RECORD_BYTES: usize = 64 * 1024;

struct Patterns {
    processes: Regex,
    credentials: Regex,
    headers: Regex,
    identifiers: Regex,
    urls: Regex,
    source: Regex,
    runtime: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: std::sync::OnceLock<Patterns> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| Patterns {
        processes: Regex::new(r"^\s+[0-9]+(?:\.[0-9]+)?\s+MiB\s+\S.*$").unwrap(),
        credentials: Regex::new(r#"(?i)(\b(?:password|passwd|token|access_token|refresh_token|api_key|apikey|secret|username|user|uid|xuid|steamid|steam_id|serial(?:_number)?|machine_id|machine_guid|uuid|disk_uuid|device_uuid|hostname|email|ip|ipv4|ipv6|ip_address|client_ip|remote_ip|local_ip|server_ip)\b["']?\s*[:=]\s*)(?:"[^"\r\n]*"|'[^'\r\n]*'|[^\s,;|}]+)"#).unwrap(),
        headers: Regex::new(r"(?i)(\b(?:authorization|cookie|set-cookie)\s*:\s*)[^\r\n]*").unwrap(),
        identifiers: Regex::new(r"(?i)[A-Z0-9._%+\-]+@[A-Z0-9.\-]+\.[A-Z]{2,}|\b(?:gh[pousr]_[A-Z0-9]{20,}|github_pat_[A-Z0-9_]{30,}|sk-(?:proj-)?[A-Z0-9_\-]{20,}|AKIA[A-Z0-9]{16})\b|\b(?:[0-9a-f]{2}:){5}[0-9a-f]{2}\b").unwrap(),
        urls: Regex::new(r#"(?i)\b(?:https?|wss?|ftp)://[^\s"'<>]+"#).unwrap(),
        source: Regex::new(r"([^/\\\s:]+\.rs)(:[0-9]+(?::[0-9]+)?)?").unwrap(),
        runtime: Regex::new(r"(?:GE-Proton|Proton-)[A-Za-z0-9._\-]+").unwrap(),
    })
}

pub(crate) struct DiagnosticFilter<'a> {
    writer: &'a mut dyn Write,
    paths: Regex,
    roots: Vec<(String, &'static str)>,
    personal_names: Option<Regex>,
    pending: Vec<u8>,
    oversized: bool,
    private_key: bool,
    written: u64,
}

impl<'a> DiagnosticFilter<'a> {
    pub(crate) fn new(writer: &'a mut dyn Write, root: &Path) -> io::Result<Self> {
        let mut roots = vec![(root.to_string_lossy().into_owned(), "<INSTALLATION>")];
        if let Ok(config) = ConfigStore::new(root.join("config.toml")).load() {
            for (path, marker) in [
                (config.game_directory, "<GAME>"),
                (config.save_data_directory, "<SAVES>"),
                (config.existing_port_directory, "<PORT>"),
            ] {
                if let Some(path) = path {
                    roots.push((path.to_string_lossy().into_owned(), marker));
                }
            }
        }
        roots.retain(|(path, _)| (2..=4096).contains(&path.len()));
        let windows: Vec<_> = roots
            .iter()
            .map(|(path, marker)| (format!("Z:{}", path.replace('/', "\\")), *marker))
            .collect();
        roots.extend(windows);
        roots.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
        let mut starts = vec![
            r"/(?:home|root|var/home|run/media|run/user|media|mnt|tmp|opt)/".to_string(),
            r"[A-Za-z]:\\".to_string(),
            r"\\\\".to_string(),
        ];
        starts.extend(roots.iter().map(|(path, _)| regex::escape(path)));
        let prefix = starts.join("|");
        let paths = Regex::new(&format!(r#""(?P<double>(?:{prefix})[^"\r\n]*)"|'(?P<single>(?:{prefix})[^'\r\n]*)'|(?P<bare>(?:{prefix})[^\r\n"'|<>]*)"#))
            .map_err(io::Error::other)?;
        // XMEM exposes game assets through its virtual G: drive.
        roots.push(("G:".to_string(), "<GAME>"));
        let mut names = Vec::new();
        for key in ["USER", "LOGNAME"] {
            if let Ok(value) = std::env::var(key)
                && (3..=255).contains(&value.len())
                && !["root", "user", "fedora", "localhost", "linux"].contains(&value.as_str())
            {
                names.push(regex::escape(&value));
            }
        }
        if let Ok(host) = std::fs::read_to_string("/etc/hostname") {
            let host = host.trim();
            if (3..=255).contains(&host.len())
                && !["root", "user", "fedora", "localhost", "linux"].contains(&host)
            {
                names.push(regex::escape(host));
            }
        }
        let personal_names = if names.is_empty() {
            None
        } else {
            Some(Regex::new(&format!(r"\b(?:{})\b", names.join("|"))).map_err(io::Error::other)?)
        };
        Ok(Self {
            writer,
            paths,
            roots,
            personal_names,
            pending: Vec::with_capacity(MAX_RECORD_BYTES),
            oversized: false,
            private_key: false,
            written: 0,
        })
    }

    fn redact_path(&self, captures: &Captures<'_>) -> String {
        let quoted = captures.name("double").or_else(|| captures.name("single"));
        let matched = quoted.or_else(|| captures.name("bare")).unwrap().as_str();
        let end = if quoted.is_some() {
            matched.len()
        } else {
            [": ", " error=", " failed", " (os error", " code="]
                .iter()
                .filter_map(|separator| matched.find(separator))
                .min()
                .unwrap_or(matched.len())
        };
        let (path, suffix) = matched.split_at(end);
        let trailing = &path[path.trim_end().len()..];
        let path = path.trim_end();
        let mut replacement = "<LOCAL_PATH>".to_string();
        for (root, marker) in &self.roots {
            if let Some(relative) = path.strip_prefix(root)
                && (relative.is_empty() || relative.starts_with(['/', '\\']))
            {
                replacement = if *marker == "<SAVES>" {
                    marker.to_string()
                } else {
                    format!("{marker}{relative}")
                };
                break;
            }
        }
        if replacement == "<LOCAL_PATH>" {
            if let Some(source) = patterns().source.find(path) {
                replacement = format!("<SOURCE>/{}", source.as_str());
            } else if let Some(runtime) = patterns().runtime.find(path) {
                replacement = format!("<RUNTIME>/{}", runtime.as_str());
            }
        }
        if captures.name("double").is_some() {
            replacement = format!("\"{replacement}\"");
        }
        if captures.name("single").is_some() {
            replacement = format!("'{replacement}'");
        }
        replacement.push_str(trailing);
        replacement.push_str(suffix);
        replacement
    }

    fn emit_record(&mut self) -> io::Result<()> {
        let line = String::from_utf8_lossy(&self.pending);
        if line.contains("-----BEGIN") && line.contains("PRIVATE KEY-----") {
            self.private_key = !line.contains("-----END");
            self.writer.write_all(b"[PRIVATE KEY REDACTED]\n")?;
            self.written += b"[PRIVATE KEY REDACTED]\n".len() as u64;
        } else if self.private_key {
            if line.contains("-----END") && line.contains("PRIVATE KEY-----") {
                self.private_key = false;
            }
        } else if self.oversized {
            let marker =
                b"[Diagnostic record larger than 64 KiB omitted for privacy-safe export]\n";
            self.writer.write_all(marker)?;
            self.written += marker.len() as u64;
        } else if !patterns().processes.is_match(line.trim_end_matches('\n'))
            && !line.contains("Close what holds memory (largest now below)")
        {
            let text = patterns().headers.replace_all(&line, "${1}[REDACTED]");
            let text = patterns().credentials.replace_all(&text, "${1}[REDACTED]");
            let text = patterns().urls.replace_all(&text, "<URL>");
            let text = self
                .paths
                .replace_all(&text, |caps: &Captures<'_>| self.redact_path(caps));
            let text = patterns().identifiers.replace_all(&text, "[REDACTED]");
            let text = match &self.personal_names {
                Some(names) => names.replace_all(&text, "<USER_OR_HOST>"),
                None => text,
            };
            self.writer.write_all(text.as_bytes())?;
            self.written += text.len() as u64;
        }
        self.pending.clear();
        self.oversized = false;
        Ok(())
    }

    pub(crate) fn finish(mut self) -> io::Result<u64> {
        if !self.pending.is_empty() || self.oversized {
            self.emit_record()?;
        }
        Ok(self.written)
    }
}

impl Write for DiagnosticFilter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for part in bytes.split_inclusive(|byte| *byte == b'\n') {
            if !self.oversized {
                if self.pending.len() + part.len() > MAX_RECORD_BYTES {
                    let available = MAX_RECORD_BYTES - self.pending.len();
                    self.pending.extend_from_slice(&part[..available]);
                    self.oversized = true;
                } else {
                    self.pending.extend_from_slice(part);
                }
            }
            if part.last() == Some(&b'\n') {
                self.emit_record()?;
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::config::LauncherConfig;

    #[test]
    fn diagnostic_details_survive_while_paths_processes_and_secrets_are_removed() {
        let temp = crate::test_support::temporary();
        let config = LauncherConfig {
            game_directory: Some("/run/media/alice/PRIVATE_DISK/Private Game/game".into()),
            save_data_directory: Some("/home/alice/Private Saves".into()),
            ..LauncherConfig::default()
        };
        ConfigStore::new(temp.0.join("config.toml"))
            .save(&config)
            .unwrap();
        let input = format!(
            "[launcher unix_utc=123] start mode=play commit=abcdef\n\
             INFO gpu: adapter=AMD vram_mb=8192 fps=60 frame_ms=16.67 shader_hash=abcdef version=3.1.0.0\n\
             INFO dstorage: path=\"G:\\common\\data.rpf\"\n\
             ERROR hle: interface_iid=87654321-4321-4321-4321-cba987654321 unsupported\n\
             Runtime: {}/runtimes/GE-Proton11-16-x86_64 | Binary: {}/versions/abcdef/victory.exe\n\
             GAME='/run/media/alice/PRIVATE_DISK/Private Game/game/shaders.rpf' error=ENOENT\n\
             save=\"/home/alice/Private Saves/user-private-id/blob\"\n\
             thread panicked at /home/alice/Private Build/src/renderer.rs:123:4: GPU timeout\n\
             user=alice email=alice@example.invalid token=\"private-token\" uuid=12345678-1234-1234-1234-123456789abc\n\
             Authorization: Bearer private-bearer-value\n\
             download=https://alice:password@example.invalid/private?token=secret\n\
             Contact alice@example.invalid\n\
             Close what holds memory (largest now below), or set KEEP_FREE lower in run.conf.\n\
             \x20\x20854 MiB firefox\n\
             \x20\x20700 MiB ChatGPT\n\
             WARN memory: available_mb=8192 kept_free_mb=4096\n",
            temp.0.display(),
            temp.0.display(),
        );
        let mut output = Vec::new();
        let mut filter = DiagnosticFilter::new(&mut output, &temp.0).unwrap();
        for byte in input.as_bytes() {
            filter.write_all(&[*byte]).unwrap();
        }
        let count = filter.finish().unwrap();
        let output = String::from_utf8(output).unwrap();
        assert_eq!(count, output.len() as u64);
        for secret in [
            "alice",
            "PRIVATE_DISK",
            "Private Game",
            "Private Saves",
            "Private Build",
            "user-private-id",
            "private-token",
            "private-bearer-value",
            "firefox",
            "ChatGPT",
            "12345678-1234-1234-1234-123456789abc",
        ] {
            assert!(!output.contains(secret), "leaked {secret}: {output}");
        }
        for diagnostic in [
            "unix_utc=123",
            "commit=abcdef",
            "adapter=AMD",
            "vram_mb=8192",
            "fps=60",
            "frame_ms=16.67",
            "shader_hash=abcdef",
            "version=3.1.0.0",
            "<GAME>\\common\\data.rpf",
            "interface_iid=87654321-4321-4321-4321-cba987654321",
            "GE-Proton11-16-x86_64",
            "victory.exe",
            "<GAME>/shaders.rpf",
            "error=ENOENT",
            "<SOURCE>/renderer.rs:123:4",
            "GPU timeout",
            "available_mb=8192",
        ] {
            assert!(
                output.contains(diagnostic),
                "missing {diagnostic}: {output}"
            );
        }
    }

    #[test]
    fn private_keys_and_oversized_records_are_marked_with_bounded_memory() {
        let temp = crate::test_support::temporary();
        let mut output = Vec::new();
        let mut filter = DiagnosticFilter::new(&mut output, &temp.0).unwrap();
        filter
            .write_all(
                b"-----BEGIN PRIVATE KEY-----\nprivate-material\n-----END PRIVATE KEY-----\n",
            )
            .unwrap();
        for _ in 0..1024 {
            filter.write_all(&[b'x'; 4096]).unwrap();
        }
        assert!(filter.pending.len() <= MAX_RECORD_BYTES);
        filter
            .write_all(b"\nERROR gpu: retained failure\n")
            .unwrap();
        filter.finish().unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(!output.contains("private-material"));
        assert!(output.contains("PRIVATE KEY REDACTED"));
        assert!(output.contains("larger than 64 KiB"));
        assert!(output.contains("retained failure"));
        assert!(output.len() < 256);
    }

    #[test]
    fn windows_paths_and_unterminated_unicode_records_are_supported() {
        let temp = crate::test_support::temporary();
        let mut output = Vec::new();
        let mut filter = DiagnosticFilter::new(&mut output, &temp.0).unwrap();
        let input = "ERROR file=\"C:\\Users\\Alice\\Private Folder\\data.bin\" code=2\nINFO shader: ação 🙂";
        for byte in input.as_bytes() {
            filter.write_all(&[*byte]).unwrap();
        }
        filter.finish().unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(!output.contains("Alice"));
        assert!(!output.contains("Private Folder"));
        assert!(output.contains("code=2"));
        assert!(output.ends_with("ação 🙂"));
    }
}
