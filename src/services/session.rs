use crate::error::{LauncherError, Result};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
#[derive(Debug, Clone)]
pub enum SessionEvent {
    Started {
        mode: String,
        low_resource: bool,
    },
    Output(String),
    Progress {
        completed: u64,
        total: Option<u64>,
        unit: &'static str,
    },
    Finished {
        success: bool,
        cancelled: bool,
    },
}
#[derive(Debug)]
pub struct SessionOutcome {
    pub success: bool,
    pub cancelled: bool,
    pub code: Option<i32>,
    pub log: PathBuf,
}
pub struct Session {
    pub events: Receiver<SessionEvent>,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<Result<SessionOutcome>>>,
}
impl Session {
    pub fn spawn(
        job: impl FnOnce(Arc<AtomicBool>, SyncSender<SessionEvent>) -> Result<SessionOutcome>
        + Send
        + 'static,
    ) -> Self {
        let (tx, events) = mpsc::sync_channel(128);
        let cancel = Arc::new(AtomicBool::new(false));
        let control = cancel.clone();
        let worker = thread::spawn(move || job(control, tx));
        Self {
            events,
            cancel,
            worker: Some(worker),
        }
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn wait(mut self) -> Result<SessionOutcome> {
        self.worker
            .take()
            .unwrap()
            .join()
            .map_err(|_| LauncherError::Validation("Falha interna no supervisor".into()))?
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.worker.is_some() {
            self.cancel();
        }
    }
}
struct Log {
    path: PathBuf,
    file: File,
    rotate: bool,
    size: u64,
}
impl Log {
    fn new(path: &Path, full_only: bool) -> Result<Self> {
        let target = if full_only {
            path.with_extension("full.log")
        } else {
            path.to_path_buf()
        };
        let file = crate::services::logs::open(&target, full_only)
            .map_err(|e| LauncherError::io(&target, e))?;
        let size = file
            .metadata()
            .map_err(|e| LauncherError::io(&target, e))?
            .len();
        Ok(Self {
            path: target,
            file,
            rotate: !full_only,
            size,
        })
    }
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        if self.rotate && self.size + bytes.len() as u64 > 8 * 1024 * 1024 {
            fs::rename(&self.path, self.path.with_extension("previous.log"))?;
            self.file = crate::services::logs::open(&self.path, true)?;
            self.size = 0;
        }
        self.file.write_all(bytes)?;
        self.size += bytes.len() as u64;
        Ok(())
    }
}
pub fn progress(line: &str) -> Option<SessionEvent> {
    let clean = strip_ansi(line);
    let words: Vec<_> = clean.split_whitespace().collect();
    if words.get(1) == Some(&"shaders") && clean.contains("shaders in the cache") {
        return Some(SessionEvent::Progress {
            completed: words[0].parse().ok()?,
            total: None,
            unit: "shaders",
        });
    }
    if words.get(1) == Some(&"of") && clean.contains("pipeline") {
        return Some(SessionEvent::Progress {
            completed: words[0].parse().ok()?,
            total: Some(words.get(2)?.parse().ok()?),
            unit: "pipelines",
        });
    }
    None
}
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut escape = false;
    for c in s.chars() {
        if c == '\u{1b}' {
            escape = true;
        } else if escape {
            if c.is_ascii_alphabetic() {
                escape = false;
            }
        } else {
            out.push(c);
        }
    }
    out
}
fn pump(
    mut input: impl Read + Send + 'static,
    log: Arc<Mutex<Log>>,
    tx: SyncSender<SessionEvent>,
    io_failed: Arc<AtomicBool>,
) -> JoinHandle<std::io::Result<()>> {
    thread::spawn(move || {
        let result = (|| {
            let mut buffer = [0; 4096];
            let mut line = Vec::with_capacity(8192);
            loop {
                let n = input.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                log.lock()
                    .map_err(|_| std::io::Error::other("log lock"))?
                    .write(&buffer[..n])?;
                for &b in &buffer[..n] {
                    if b == b'\n' || line.len() == 8192 {
                        let clean = strip_ansi(&String::from_utf8_lossy(&line));
                        if let Some(event) = progress(&clean) {
                            let _ = tx.try_send(event);
                        }
                        let _ = tx.try_send(SessionEvent::Output(clean));
                        line.clear();
                    }
                    if b != b'\n' {
                        line.push(b);
                    }
                }
            }
            if !line.is_empty() {
                let _ = tx.try_send(SessionEvent::Output(strip_ansi(&String::from_utf8_lossy(
                    &line,
                ))));
            }
            Ok(())
        })();
        if result.is_err() {
            io_failed.store(true, Ordering::Relaxed);
        }
        result
    })
}
pub fn supervise(
    command: Command,
    mode: &str,
    log_path: &Path,
    cancel: &AtomicBool,
    tx: &SyncSender<SessionEvent>,
) -> Result<SessionOutcome> {
    supervise_version(
        command,
        mode,
        log_path,
        cancel,
        tx,
        crate::models::version::INITIAL_XMEM_COMMIT,
    )
}
pub(crate) fn supervise_version(
    mut command: Command,
    mode: &str,
    log_path: &Path,
    cancel: &AtomicBool,
    tx: &SyncSender<SessionEvent>,
    commit: &str,
) -> Result<SessionOutcome> {
    let full_only = mode == "play";
    let log = Arc::new(Mutex::new(Log::new(log_path, full_only)?));
    record(
        &log,
        &format!("start mode={mode} commit={commit}"),
        log_path,
    )?;
    let mut child = command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| LauncherError::io(log_path, e))?;
    let _ = tx.try_send(SessionEvent::Started {
        mode: mode.into(),
        low_resource: mode == "play",
    });
    let io_failed = Arc::new(AtomicBool::new(false));
    let stdout = pump(
        child.stdout.take().unwrap(),
        log.clone(),
        tx.clone(),
        io_failed.clone(),
    );
    let stderr = pump(
        child.stderr.take().unwrap(),
        log.clone(),
        tx.clone(),
        io_failed.clone(),
    );
    let status: ExitStatus = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| LauncherError::io(log_path, e))?
        {
            break status;
        }
        if cancel.load(Ordering::Relaxed) || io_failed.load(Ordering::Relaxed) {
            stop(&mut child, mode);
            break child.wait().map_err(|e| LauncherError::io(log_path, e))?;
        }
        thread::sleep(Duration::from_millis(200));
    };
    let mut read_error = None;
    for reader in [stdout, stderr] {
        let result = reader
            .join()
            .map_err(|_| LauncherError::Validation("Leitor de log interrompido".into()))
            .and_then(|r| r.map_err(|e| LauncherError::io(log_path, e)));
        if let Err(e) = result {
            read_error = Some(e);
        }
    }
    if let Some(error) = read_error {
        return Err(error);
    }
    let cancelled = cancel.load(Ordering::Relaxed);
    let success = status.success() && !cancelled;
    record(
        &log,
        &format!(
            "finish mode={mode} success={success} cancelled={cancelled} exit={:?}",
            status.code()
        ),
        log_path,
    )?;
    drop(log);
    if full_only {
        crate::services::log_copy::cleanup_temp_copy();
    }
    let mut final_log = if full_only {
        log_path.with_extension("full.log")
    } else {
        log_path.into()
    };
    if full_only && let Ok(Some(staged)) = crate::services::log_copy::stage_for_archive(&final_log)
    {
        let stem = log_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("play")
            .to_owned();
        final_log = staged.clone();
        thread::spawn(move || {
            let _ = crate::services::log_copy::compress_and_prune(
                &staged,
                &stem,
                crate::services::log_copy::MAX_ARCHIVED_SESSIONS,
            );
        });
    }
    let _ = tx.try_send(SessionEvent::Finished { success, cancelled });
    Ok(SessionOutcome {
        success,
        cancelled,
        code: status.code(),
        log: final_log,
    })
}
fn record(log: &Arc<Mutex<Log>>, message: &str, path: &Path) -> Result<()> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    log.lock()
        .map_err(|_| LauncherError::Validation("Falha de acesso ao log".into()))?
        .write(format!("\n[launcher unix_utc={timestamp}] {message}\n").as_bytes())
        .map_err(|e| LauncherError::io(path, e))
}
fn stop(child: &mut Child, mode: &str) {
    let unit = format!("um-{mode}-{}.scope", child.id());
    let _ = Command::new("/usr/bin/timeout")
        .args(["5", "/usr/bin/systemctl", "--user", "stop", &unit])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("/usr/bin/timeout")
        .args([
            "5",
            "/usr/bin/systemctl",
            "--user",
            "kill",
            "--signal=KILL",
            "--kill-whom=all",
            &unit,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("/usr/bin/kill")
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
}

#[cfg(test)]
mod full_log_tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn session_logs_refuse_symlinks_without_changing_the_document() {
        let temp = crate::test_support::temporary();
        let victim = temp.0.join("document.txt");
        fs::write(&victim, "preserved").unwrap();
        let log = temp.0.join("play.log");
        symlink(&victim, &log).unwrap();
        symlink(&victim, log.with_extension("full.log")).unwrap();
        assert!(Log::new(&log, false).is_err());
        assert!(Log::new(&log, true).is_err());
        assert_eq!(fs::read_to_string(&victim).unwrap(), "preserved");
    }
    #[test]
    fn full_log_avoids_duplication_and_can_be_read_while_open() {
        let temp = crate::test_support::temporary();
        let path = temp.0.join("play.log");
        let mut log = Log::new(&path, true).unwrap();
        log.write(&vec![b'a'; 8 * 1024 * 1024]).unwrap();
        log.write(b"after 8mib").unwrap();
        assert!(!path.exists());
        assert!(!path.with_extension("previous.log").exists());
        let snapshot =
            crate::services::log_copy::snapshot(&path.with_extension("full.log")).unwrap();
        assert_eq!(snapshot.len(), 8 * 1024 * 1024 + 10);
        assert!(snapshot.ends_with("after 8mib"));
        log.write(b" more").unwrap();
        assert!(!snapshot.ends_with(" more"));
        assert!(
            crate::services::log_copy::snapshot(&path.with_extension("full.log"))
                .unwrap()
                .ends_with(" more")
        );
        assert_eq!(
            fs::metadata(path.with_extension("full.log"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}
