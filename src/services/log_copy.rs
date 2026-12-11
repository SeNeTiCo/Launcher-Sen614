use crate::error::{LauncherError, Result};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

pub const MAX_ARCHIVED_SESSIONS: usize = 10;
const IO_BUFFER_SIZE: usize = 64 * 1024;
const XZ_MEMORY_LIMIT: &str = "128MiB";
static TEMP_COPY_DIRECTORY: Mutex<Option<crate::services::signatures::Temporary>> =
    Mutex::new(None);

pub fn game_log_stem(root: &Path) -> &'static str {
    if crate::core::reference::selected(root) {
        "reference-play"
    } else {
        "play"
    }
}

/// Read only the bytes present when opened; a running writer need not stop.
pub fn snapshot(path: &Path) -> Result<String> {
    let file = File::open(path).map_err(|e| LauncherError::io(path, e))?;
    let length = file
        .metadata()
        .map_err(|e| LauncherError::io(path, e))?
        .len();
    let mut bytes = Vec::new();
    file.take(length)
        .read_to_end(&mut bytes)
        .map_err(|e| LauncherError::io(path, e))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Rename an active `.full.log` to a unique timestamped path before background compression.
pub fn stage_for_archive(active_full_log: &Path) -> Result<Option<PathBuf>> {
    if !active_full_log.is_file() {
        return Ok(None);
    }
    let dir = active_full_log
        .parent()
        .ok_or_else(|| LauncherError::Validation("Caminho de log sem diretório pai".into()))?;
    let file_name = active_full_log
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| LauncherError::Validation("Nome de arquivo de log inválido".into()))?;
    let stem = file_name.strip_suffix(".full.log").unwrap_or(file_name);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let pid = std::process::id();
    for seq in 0u32..1000 {
        let candidate = dir.join(format!("{stem}-{ts:012}-{pid}-{seq:03}.full.log"));
        if !candidate.exists() && !candidate.with_extension("log.xz").exists() {
            fs::rename(active_full_log, &candidate)
                .map_err(|e| LauncherError::io(active_full_log, e))?;
            return Ok(Some(candidate));
        }
    }
    Err(LauncherError::Validation(
        "Não foi possível reservar nome único para compactação do log".into(),
    ))
}

/// Compress a staged `.full.log` using xz at low CPU/IO priority with a memory limit,
/// verify integrity with `xz -t`, atomically publish with mode 0600, remove the raw log,
/// and prune archives beyond `MAX_ARCHIVED_SESSIONS`.
pub fn compress_and_prune(staged_log: &Path, stem: &str, max_keep: usize) -> Result<PathBuf> {
    let dir = staged_log
        .parent()
        .ok_or_else(|| LauncherError::Validation("Caminho de log sem diretório pai".into()))?;
    let name = staged_log
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| LauncherError::Validation("Nome de arquivo de log inválido".into()))?;
    let final_path = dir.join(format!("{name}.xz"));
    let tmp_path = dir.join(format!("{name}.xz.tmp"));

    let _ = fs::remove_file(&tmp_path);
    let tmp_file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp_path)
        .map_err(|e| LauncherError::io(&tmp_path, e))?;
    tmp_file
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|e| LauncherError::io(&tmp_path, e))?;

    let status = crate::services::processes::command("/usr/bin/nice")
        .env_remove("XZ_OPT")
        .env_remove("XZ_DEFAULTS")
        .args([
            "-n",
            "19",
            "/usr/bin/ionice",
            "-c",
            "3",
            "/usr/bin/xz",
            "-9",
            "-e",
            "-T1",
        ])
        .arg(format!("--memlimit-compress={XZ_MEMORY_LIMIT}"))
        .args(["--stdout", "--"])
        .arg(staged_log)
        .stdin(Stdio::null())
        .stdout(Stdio::from(tmp_file))
        .stderr(Stdio::null())
        .status();

    let ok = matches!(status, Ok(s) if s.success());
    if !ok {
        let _ = fs::remove_file(&tmp_path);
        return Err(LauncherError::Validation(
            "Falha ao compactar o log da sessão com xz".into(),
        ));
    }

    let test_status = crate::services::processes::command("/usr/bin/xz")
        .env_remove("XZ_OPT")
        .env_remove("XZ_DEFAULTS")
        .arg("--test")
        .arg(format!("--memlimit-decompress={XZ_MEMORY_LIMIT}"))
        .arg("--")
        .arg(&tmp_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !matches!(test_status, Ok(s) if s.success()) {
        let _ = fs::remove_file(&tmp_path);
        return Err(LauncherError::Validation(
            "Falha na verificação de integridade do log compactado".into(),
        ));
    }

    fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600))
        .map_err(|e| LauncherError::io(&tmp_path, e))?;
    fs::rename(&tmp_path, &final_path).map_err(|e| LauncherError::io(&final_path, e))?;
    let _ = fs::remove_file(staged_log);
    let _ = prune_archives(dir, stem, max_keep);
    Ok(final_path)
}

pub fn prune_archives(dir: &Path, stem: &str, max_keep: usize) -> Result<()> {
    let prefix = format!("{stem}-");
    let mut archives: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| LauncherError::io(dir, e))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".full.log.xz"))
        })
        .collect();
    archives.sort();
    if archives.len() > max_keep {
        let to_remove = archives.len() - max_keep;
        for old in &archives[..to_remove] {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

fn decompress_xz(path: &Path) -> Result<String> {
    let output = crate::services::processes::command("/usr/bin/xz")
        .env_remove("XZ_OPT")
        .env_remove("XZ_DEFAULTS")
        .args(["--decompress", "--stdout"])
        .arg(format!("--memlimit-decompress={XZ_MEMORY_LIMIT}"))
        .arg("--")
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| LauncherError::io(path, e))?;
    if !output.status.success() {
        return Err(LauncherError::Validation(format!(
            "Falha ao descompactar o log {}",
            path.display()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn newest_matching(dir: &Path, prefix: &str, suffix: &str) -> Option<PathBuf> {
    let mut matches: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(prefix) && n.ends_with(suffix))
        })
        .collect();
    matches.sort();
    matches.pop()
}

enum LogSource {
    Raw(PathBuf),
    Xz(PathBuf),
    Legacy,
}

fn resolve_game_log_source(root: &Path, stem: &str) -> Option<LogSource> {
    let logs = root.join("logs");
    let active = logs.join(format!("{stem}.full.log"));
    if active.is_file() {
        return Some(LogSource::Raw(active));
    }
    let prefix = format!("{stem}-");
    let staged = newest_matching(&logs, &prefix, ".full.log");
    let archived = newest_matching(&logs, &prefix, ".full.log.xz");
    match (staged, archived) {
        (Some(raw), Some(xz)) => {
            let archived_session = xz.with_extension("");
            return Some(if raw >= archived_session {
                LogSource::Raw(raw)
            } else {
                LogSource::Xz(xz)
            });
        }
        (Some(raw), None) => return Some(LogSource::Raw(raw)),
        (None, Some(xz)) => return Some(LogSource::Xz(xz)),
        (None, None) => {}
    }
    let legacy = logs.join(format!("{stem}.log"));
    if legacy.is_file() {
        return Some(LogSource::Legacy);
    }
    None
}

pub fn game_log(root: &Path) -> Result<String> {
    game_log_for_stem(root, game_log_stem(root))
}

pub fn game_log_for_stem(root: &Path, stem: &str) -> Result<String> {
    let logs = root.join("logs");
    match resolve_game_log_source(root, stem) {
        Some(LogSource::Raw(path)) => match snapshot(&path) {
            Ok(text) => return Ok(text),
            Err(LauncherError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                if let Some(LogSource::Xz(archive)) = resolve_game_log_source(root, stem) {
                    return decompress_xz(&archive);
                }
            }
            Err(error) => return Err(error),
        },
        Some(LogSource::Xz(path)) => return decompress_xz(&path),
        _ => {}
    }
    // Older launcher sessions did not preserve a full spool. Copy retained output honestly.
    let path = logs.join(format!("{stem}.log"));
    let mut result =
        String::from("[Sessão anterior à atualização: copiando o histórico ainda disponível.]\n");
    let previous = path.with_extension("previous.log");
    if previous.is_file() {
        result.push_str(&snapshot(&previous)?);
    }
    result.push_str(&snapshot(&path)?);
    Ok(result)
}

pub struct CopiedFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub copied_as_file: bool,
}

// Preserve UTF-8 and ANSI state across reads, including lines without a newline.
struct LogCleaner<'a> {
    writer: &'a mut dyn Write,
    escaped: bool,
    pending: Vec<u8>,
    written: u64,
}

impl<'a> LogCleaner<'a> {
    fn new(writer: &'a mut dyn Write) -> Self {
        Self {
            writer,
            escaped: false,
            pending: Vec::with_capacity(IO_BUFFER_SIZE + 3),
            written: 0,
        }
    }

    fn copy(&mut self, mut reader: impl Read) -> io::Result<()> {
        let mut buffer = [0; IO_BUFFER_SIZE];
        loop {
            let count = match reader.read(&mut buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if count == 0 {
                return Ok(());
            }
            self.pending.extend_from_slice(&buffer[..count]);
            self.flush_pending(false)?;
        }
    }

    fn flush_pending(&mut self, finished: bool) -> io::Result<()> {
        let mut consumed = 0;
        let mut output = Vec::with_capacity(IO_BUFFER_SIZE);
        while consumed < self.pending.len() {
            match std::str::from_utf8(&self.pending[consumed..]) {
                Ok(text) => {
                    append_clean(text, &mut self.escaped, &mut output);
                    consumed = self.pending.len();
                }
                Err(error) => {
                    let valid_end = consumed + error.valid_up_to();
                    let text = std::str::from_utf8(&self.pending[consumed..valid_end])
                        .expect("UTF-8 prefix validated by from_utf8");
                    append_clean(text, &mut self.escaped, &mut output);
                    consumed = valid_end;
                    match error.error_len() {
                        Some(length) => {
                            append_clean("\u{fffd}", &mut self.escaped, &mut output);
                            consumed += length;
                        }
                        None if finished => {
                            append_clean("\u{fffd}", &mut self.escaped, &mut output);
                            consumed = self.pending.len();
                        }
                        None => break,
                    }
                }
            }
        }
        self.writer.write_all(&output)?;
        self.written += output.len() as u64;
        self.pending.copy_within(consumed.., 0);
        self.pending.truncate(self.pending.len() - consumed);
        Ok(())
    }

    fn finish(mut self) -> io::Result<u64> {
        self.flush_pending(true)?;
        Ok(self.written)
    }
}

fn append_clean(text: &str, escaped: &mut bool, output: &mut Vec<u8>) {
    for character in text.chars() {
        if character == '\u{1b}' {
            *escaped = true;
        } else if *escaped {
            if character.is_ascii_alphabetic() {
                *escaped = false;
            }
        } else {
            let mut encoded = [0; 4];
            output.extend_from_slice(character.encode_utf8(&mut encoded).as_bytes());
        }
        // The previous exporter cleaned one line at a time.
        if character == '\n' {
            *escaped = false;
        }
    }
}

fn stream_clean_lines(reader: impl Read, writer: &mut impl Write) -> io::Result<u64> {
    let mut cleaner = LogCleaner::new(writer);
    cleaner.copy(reader)?;
    cleaner.finish()
}

fn copy_snapshot(path: &Path, cleaner: &mut LogCleaner<'_>) -> Result<()> {
    let file = File::open(path).map_err(|e| LauncherError::io(path, e))?;
    let length = file
        .metadata()
        .map_err(|e| LauncherError::io(path, e))?
        .len();
    cleaner
        .copy(file.take(length))
        .map_err(|e| LauncherError::io(path, e))
}

/// Export port diagnostics with ANSI removal and bounded privacy filtering.
pub fn write_clean_txt_for_stem(root: &Path, stem: &str, destination: &Path) -> Result<u64> {
    match export_clean_txt(root, stem, destination) {
        Err(LauncherError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
            export_clean_txt(root, stem, destination)
        }
        result => result,
    }
}

fn export_clean_txt(root: &Path, stem: &str, destination: &Path) -> Result<u64> {
    let source = resolve_game_log_source(root, stem).ok_or_else(|| {
        LauncherError::Validation("Nenhum log de jogo encontrado para copiar".into())
    })?;
    let parent = destination
        .parent()
        .ok_or_else(|| LauncherError::Validation("Destino de log sem diretório pai".into()))?;
    fs::create_dir_all(parent).map_err(|e| LauncherError::io(parent, e))?;
    let tmp = destination.with_extension("txt.tmp");
    let _ = fs::remove_file(&tmp);
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| LauncherError::io(&tmp, e))?;
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|e| LauncherError::io(&tmp, e))?;

    let result = (|| -> Result<u64> {
        let mut bw = BufWriter::with_capacity(64 * 1024, file);
        let mut diagnostic = crate::services::diagnostic_log::DiagnosticFilter::new(&mut bw, root)
            .map_err(|e| LauncherError::io(&tmp, e))?;
        match source {
            LogSource::Raw(path) => {
                let src = File::open(&path).map_err(|e| LauncherError::io(&path, e))?;
                let length = src
                    .metadata()
                    .map_err(|e| LauncherError::io(&path, e))?
                    .len();
                stream_clean_lines(src.take(length), &mut diagnostic)
                    .map_err(|e| LauncherError::io(&tmp, e))?;
            }
            LogSource::Xz(path) => {
                let mut child = crate::services::processes::command("/usr/bin/xz")
                    .env_remove("XZ_OPT")
                    .env_remove("XZ_DEFAULTS")
                    .args(["--decompress", "--stdout"])
                    .arg(format!("--memlimit-decompress={XZ_MEMORY_LIMIT}"))
                    .arg("--")
                    .arg(&path)
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| LauncherError::io(&path, e))?;
                let stdout = child.stdout.take().unwrap();
                let streamed = stream_clean_lines(stdout, &mut diagnostic);
                if streamed.is_err() {
                    let _ = child.kill();
                }
                let status = child.wait().map_err(|e| LauncherError::io(&path, e))?;
                streamed.map_err(|e| LauncherError::io(&tmp, e))?;
                if !status.success() {
                    return Err(LauncherError::Validation(format!(
                        "Falha ao descompactar o log {}",
                        path.display()
                    )));
                }
            }
            LogSource::Legacy => {
                let mut cleaner = LogCleaner::new(&mut diagnostic);
                cleaner
                    .copy(
                        "[Sessão anterior à atualização: copiando o histórico ainda disponível.]\n"
                            .as_bytes(),
                    )
                    .map_err(|e| LauncherError::io(&tmp, e))?;
                let current = root.join("logs").join(format!("{stem}.log"));
                let previous = current.with_extension("previous.log");
                if previous.is_file() {
                    copy_snapshot(&previous, &mut cleaner)?;
                }
                copy_snapshot(&current, &mut cleaner)?;
                cleaner.finish().map_err(|e| LauncherError::io(&tmp, e))?;
            }
        };
        let bytes = diagnostic
            .finish()
            .map_err(|e| LauncherError::io(&tmp, e))?;
        bw.flush().map_err(|e| LauncherError::io(&tmp, e))?;
        bw.get_ref()
            .sync_all()
            .map_err(|e| LauncherError::io(&tmp, e))?;
        Ok(bytes)
    })();

    match result {
        Ok(bytes) => {
            fs::rename(&tmp, destination).map_err(|e| LauncherError::io(destination, e))?;
            Ok(bytes)
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

pub fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for &b in path.as_os_str().as_encoded_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            uri.push(b as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

fn copy_file_to_wayland_clipboard(path: &Path) -> bool {
    let mut child = match crate::services::processes::command("/usr/bin/wl-copy")
        .args(["--type", "text/uri-list"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    let uri_line = format!("{}\r\n", file_uri(path));
    if let Some(mut stdin) = child.stdin.take()
        && stdin.write_all(uri_line.as_bytes()).is_err()
    {
        return false;
    }
    matches!(child.wait(), Ok(s) if s.success())
}

fn prepare_log_copy(
    root: &Path,
    stem: &str,
) -> Result<(crate::services::signatures::Temporary, u64)> {
    let logs = fs::canonicalize(root.join("logs"))
        .map_err(|error| LauncherError::io(root.join("logs"), error))?;
    // The export's parent must not let another local user replace the private folder.
    // Root-owned sticky temporary roots are safe ancestors for user-owned children.
    let process = Path::new("/proc/self");
    let owner = fs::metadata(process)
        .map_err(|error| LauncherError::io(process, error))?
        .uid();
    for parent in logs.ancestors() {
        let metadata = parent
            .metadata()
            .map_err(|error| LauncherError::io(parent, error))?;
        let permissions = metadata.permissions().mode();
        if (metadata.uid() != owner && metadata.uid() != 0)
            || (permissions & 0o022 != 0 && permissions & 0o1000 == 0)
        {
            return Err(LauncherError::Validation(
                "Diretório de exportação do log não é privado".into(),
            ));
        }
    }
    let directory = crate::services::signatures::Temporary::new(&logs)?;
    let path = directory.0.join("log-completo.txt");
    let bytes = write_clean_txt_for_stem(root, stem, &path)?;
    Ok((directory, bytes))
}

pub fn cleanup_temp_copy() {
    TEMP_COPY_DIRECTORY
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .take();
}

/// Generate a temporary ANSI-free `log-completo.txt` in a private folder under the installation logs (mode 0600)
/// and copy it as a file URI to the Wayland clipboard.
pub fn copy_game_log_file(root: &Path) -> Result<CopiedFile> {
    let stem = game_log_stem(root);
    let mut active_copy = TEMP_COPY_DIRECTORY.lock().map_err(|_| {
        LauncherError::Validation("Falha ao acessar o arquivo temporário do log".into())
    })?;
    let (directory, bytes) = prepare_log_copy(root, stem)?;
    let dest = directory.0.join("log-completo.txt");
    let copied_as_file = copy_file_to_wayland_clipboard(&dest);
    // Keep the URI target alive until the next copy, session completion or app close.
    *active_copy = Some(directory);
    Ok(CopiedFile {
        path: dest,
        bytes,
        copied_as_file,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_copy_works_while_archive_is_pending() {
        let temp = crate::test_support::temporary();
        let logs = temp.0.join("logs");
        fs::create_dir(&logs).unwrap();
        fs::write(
            logs.join("play-000000000001-1-000.full.log"),
            "INFO fps=42\n",
        )
        .unwrap();
        fs::write(logs.join("play-000000000001-1-000.full.log.xz.tmp"), "").unwrap();
        let (directory, bytes) = prepare_log_copy(&temp.0, "play").unwrap();
        assert_eq!(bytes, 12);
        assert_eq!(
            fs::read_to_string(directory.0.join("log-completo.txt")).unwrap(),
            "INFO fps=42\n"
        );
    }

    #[test]
    fn newer_archive_wins_over_an_abandoned_raw_log() {
        let temp = crate::test_support::temporary();
        let logs = temp.0.join("logs");
        fs::create_dir(&logs).unwrap();
        fs::write(logs.join("play-000000000001-1-000.full.log"), "old\n").unwrap();
        let recent = logs.join("play-000000000002-1-000.full.log");
        fs::write(&recent, "INFO fps=60\n").unwrap();
        compress_and_prune(&recent, "play", 10).unwrap();
        assert_eq!(game_log_for_stem(&temp.0, "play").unwrap(), "INFO fps=60\n");
        let (directory, _) = prepare_log_copy(&temp.0, "play").unwrap();
        assert_eq!(
            fs::read_to_string(directory.0.join("log-completo.txt")).unwrap(),
            "INFO fps=60\n"
        );
    }

    #[test]
    fn compress_verify_read_export_and_prune_work_end_to_end() {
        let temp = crate::test_support::temporary();
        let logs = temp.0.join("logs");
        fs::create_dir_all(&logs).unwrap();

        let active = logs.join("play.full.log");
        let payload = "linha 1\n".repeat(4000);
        fs::write(&active, &payload).unwrap();

        let staged = stage_for_archive(&active).unwrap().unwrap();
        assert!(!active.exists());
        assert!(staged.is_file());

        let archived = compress_and_prune(&staged, "play", 2).unwrap();
        assert!(!staged.exists());
        assert!(archived.is_file());
        assert_eq!(
            fs::metadata(&archived).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(fs::metadata(&archived).unwrap().len() < payload.len() as u64 / 5);

        let restored = game_log_for_stem(&temp.0, "play").unwrap();
        assert_eq!(restored, payload);

        let clean_txt = temp.0.join("clean.txt");
        let clean_bytes = write_clean_txt_for_stem(&temp.0, "play", &clean_txt).unwrap();
        assert_eq!(clean_bytes as usize, payload.len());
        assert_eq!(fs::read_to_string(&clean_txt).unwrap(), payload);
        assert_eq!(
            fs::metadata(&clean_txt).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            file_uri(Path::new("/tmp/meu log/arquivo.txt")),
            "file:///tmp/meu%20log/arquivo.txt"
        );

        // Create two more archives and verify retention keeps only the 2 newest.
        for i in 0..2 {
            let extra = logs.join("play.full.log");
            fs::write(&extra, format!("sessao {i}\n")).unwrap();
            let s = stage_for_archive(&extra).unwrap().unwrap();
            compress_and_prune(&s, "play", 2).unwrap();
        }
        let remaining: Vec<_> = fs::read_dir(&logs)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".full.log.xz"))
            .collect();
        assert_eq!(remaining.len(), 2);
    }
}

#[cfg(test)]
mod security_tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn raw_and_archived_exports_apply_the_same_privacy_filter() {
        let temp = crate::test_support::temporary();
        let logs = temp.0.join("logs");
        fs::create_dir(&logs).unwrap();
        let source = logs.join("play.full.log");
        let payload = "INFO gpu: fps=60 frame_ms=16.7 vram_mb=8192\nERROR shader: user=alice path='/home/alice/Private Folder/shader.bin' code=2\nContact alice@example.invalid\n   700 MiB ChatGPT\n";
        fs::write(&source, payload).unwrap();
        let target = temp.0.join("diagnostic.txt");
        let count = write_clean_txt_for_stem(&temp.0, "play", &target).unwrap();
        let expected = fs::read_to_string(&target).unwrap();
        assert_eq!(count, expected.len() as u64);
        assert!(!expected.contains("alice"));
        assert!(!expected.contains("Private Folder"));
        assert!(!expected.contains("ChatGPT"));
        assert!(expected.contains("fps=60"));
        assert!(expected.contains("ERROR shader:"));
        assert!(expected.contains("code=2"));
        assert_eq!(fs::read_to_string(&source).unwrap(), payload);
        let staged = stage_for_archive(&source).unwrap().unwrap();
        compress_and_prune(&staged, "play", 10).unwrap();
        let count = write_clean_txt_for_stem(&temp.0, "play", &target).unwrap();
        assert_eq!(count, expected.len() as u64);
        assert_eq!(fs::read_to_string(target).unwrap(), expected);
    }

    struct GeneratedLog {
        left: usize,
        consumed: Rc<Cell<usize>>,
    }
    impl Read for GeneratedLog {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.left.min(buffer.len());
            buffer[..count].fill(b'x');
            self.left -= count;
            self.consumed.set(self.consumed.get() + count);
            Ok(count)
        }
    }
    struct CountingOutput {
        consumed: Rc<Cell<usize>>,
        first_write: Option<usize>,
        bytes: usize,
        largest_write: usize,
    }
    impl Write for CountingOutput {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.first_write.get_or_insert(self.consumed.get());
            self.bytes += buffer.len();
            self.largest_write = self.largest_write.max(buffer.len());
            Ok(buffer.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn huge_line_is_exported_completely_with_bounded_reads_and_writes() {
        let consumed = Rc::new(Cell::new(0));
        let input = GeneratedLog {
            left: 16 * 1024 * 1024,
            consumed: consumed.clone(),
        };
        let mut output = CountingOutput {
            consumed,
            first_write: None,
            bytes: 0,
            largest_write: 0,
        };
        assert_eq!(
            stream_clean_lines(input, &mut output).unwrap(),
            16 * 1024 * 1024
        );
        assert_eq!(output.bytes, 16 * 1024 * 1024);
        assert!(output.first_write.unwrap() <= IO_BUFFER_SIZE);
        assert!(output.largest_write <= IO_BUFFER_SIZE);
    }

    struct SmallReads<'a> {
        bytes: &'a [u8],
        chunk: usize,
    }
    impl Read for SmallReads<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.bytes.len().min(buffer.len()).min(self.chunk);
            buffer[..count].copy_from_slice(&self.bytes[..count]);
            self.bytes = &self.bytes[count..];
            Ok(count)
        }
    }

    #[test]
    fn streaming_preserves_unicode_invalid_bytes_and_ansi_across_chunk_boundaries() {
        let mut input = "Ação 🙂 \x1b[38;5;42mtexto\x1b[0m
"
        .as_bytes()
        .repeat(3000);
        input.extend(0..=255);
        input.extend_from_slice(b"\npartial:\xe2\x82\xac\x1b[\nnext\n\xef\xbf");
        let expected: String = input
            .split_inclusive(|b| *b == b'\n')
            .map(|line| crate::services::session::strip_ansi(&String::from_utf8_lossy(line)))
            .collect();
        for chunk in [1, 2, 7, IO_BUFFER_SIZE - 1, IO_BUFFER_SIZE] {
            let mut output = Vec::new();
            stream_clean_lines(
                SmallReads {
                    bytes: &input,
                    chunk,
                },
                &mut output,
            )
            .unwrap();
            assert_eq!(
                String::from_utf8(output).unwrap(),
                expected,
                "chunk size {chunk}"
            );
        }
    }

    #[test]
    fn private_export_ignores_existing_symlink_and_cleans_up_its_own_directory() {
        use std::os::unix::fs::symlink;
        let temp = crate::test_support::temporary();
        let root = temp.0.join("installation");
        let logs = root.join("logs");
        let victim = temp.0.join("other-folder");
        fs::create_dir_all(&logs).unwrap();
        fs::create_dir(&victim).unwrap();
        fs::write(victim.join("log-completo.txt"), "existing document").unwrap();
        symlink(&victim, logs.join("victory-xmem-launcher")).unwrap();
        symlink(
            victim.join("log-completo.txt"),
            logs.join("log-completo.txt"),
        )
        .unwrap();
        fs::write(
            logs.join("play.full.log"),
            "the full log
",
        )
        .unwrap();
        let before = victim.metadata().unwrap().permissions().mode();
        let (directory, bytes) = prepare_log_copy(&root, "play").unwrap();
        let path = directory.0.join("log-completo.txt");
        assert_eq!(bytes, 13);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "the full log
"
        );
        assert_eq!(
            fs::read_to_string(victim.join("log-completo.txt")).unwrap(),
            "existing document"
        );
        assert_eq!(victim.metadata().unwrap().permissions().mode(), before);
        assert_eq!(
            directory.0.metadata().unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        drop(directory);
        assert!(!path.exists());
    }

    #[test]
    fn legacy_logs_are_streamed_in_order_and_old_xz_archives_remain_readable() {
        let temp = crate::test_support::temporary();
        let logs = temp.0.join("logs");
        fs::create_dir(&logs).unwrap();
        fs::write(
            logs.join("play.previous.log"),
            "anterior ação
",
        )
        .unwrap();
        fs::write(
            logs.join("play.log"),
            "\x1b[32mcurrent\x1b[0m
",
        )
        .unwrap();
        let target = temp.0.join("log-completo.txt");
        let expected =
            crate::services::session::strip_ansi(&game_log_for_stem(&temp.0, "play").unwrap());
        write_clean_txt_for_stem(&temp.0, "play", &target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), expected);
        let payload = "arquivo anterior completo 🙂
"
        .repeat(100);
        let input = logs.join("play-000000000001.full.log");
        fs::write(&input, &payload).unwrap();
        let status = crate::services::processes::command("/usr/bin/xz")
            .env_remove("XZ_OPT")
            .env_remove("XZ_DEFAULTS")
            .args(["-9", "-e", "-T1", "--"])
            .arg(&input)
            .status()
            .unwrap();
        assert!(status.success());
        write_clean_txt_for_stem(&temp.0, "play", &target).unwrap();
        assert_eq!(fs::read_to_string(target).unwrap(), payload);
    }
}
