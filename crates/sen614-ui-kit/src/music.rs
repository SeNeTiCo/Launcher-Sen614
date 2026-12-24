use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// Optional menu audio. No playback or disk writes occur in App::default/tests.
#[derive(Default)]
pub struct Music {
    child: Option<Child>,
    media: Option<PathBuf>,
    started: Option<Instant>,
    offset: f64,
    pub muted: bool,
}

impl Music {
    fn prepare(&mut self) -> std::io::Result<PathBuf> {
        if let Some(path) = &self.media {
            return Ok(path.clone());
        }
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = base.join(format!("victory-menu-{}-{nonce}.webm", std::process::id()));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)?;
        // Own the temporary path before writing so Drop also cleans up a failed write.
        self.media = Some(path.clone());
        file.write_all(include_bytes!("../assets/audio/menu.webm"))?;
        Ok(path)
    }

    pub fn start(&mut self) {
        if self.muted || self.child.is_some() {
            return;
        }
        if !std::path::Path::new("/usr/bin/ffplay").is_file() {
            self.muted = true;
            return;
        }
        let Ok(file) = self.prepare() else {
            self.muted = true;
            return;
        };
        match Command::new("/usr/bin/ffplay")
            .args([
                "-nodisp",
                "-vn",
                "-autoexit",
                "-loglevel",
                "error",
                "-volume",
                "35",
                "-ss",
            ])
            .arg(format!("{:.3}", self.offset))
            .arg(file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => {
                self.child = Some(child);
                self.started = Some(Instant::now());
            }
            Err(_) => {
                self.muted = true;
            }
        }
    }

    pub fn pause(&mut self) {
        if let Some(started) = self.started.take() {
            self.offset = (self.offset + started.elapsed().as_secs_f64()) % 228.181;
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn toggle(&mut self) {
        if self.muted {
            self.muted = false;
            self.start();
        } else {
            self.pause();
            self.muted = true;
        }
    }

    /// Silences this instance while keeping it controllable by its owner.
    pub fn disable(&mut self) {
        self.pause();
        self.muted = true;
    }

    /// Stops playback and removes the temporary media file before app exit.
    pub fn shutdown(&mut self) {
        self.pause();
        if let Some(path) = self.media.take() {
            let _ = fs::remove_file(path);
        }
    }
}

impl Drop for Music {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutdown_stops_child_and_removes_media() {
        let path = std::env::temp_dir().join(format!(
            "sen614-music-test-{}-{}.webm",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::write(&path, b"test").unwrap();
        let child = Command::new("/bin/sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let child_pid = child.id();
        let mut music = Music {
            child: Some(child),
            media: Some(path.clone()),
            ..Music::default()
        };
        music.shutdown();
        assert!(music.child.is_none());
        assert!(!path.exists());
        assert!(!PathBuf::from(format!("/proc/{child_pid}")).exists());
    }
}
