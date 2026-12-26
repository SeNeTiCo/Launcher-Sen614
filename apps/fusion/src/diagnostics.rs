//! Detailed diagnostic logging and sanitized log export for Fusion,
//! adapted from Sen614 v0.5.0 (`diagnostic_log.rs` + `log_copy.rs`).

use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Stdio,
    time::{SystemTime, UNIX_EPOCH},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::host,
};

use crate::{
    paths,
    ports::{ConsoleProfile, larp_more_better as lmb, larp_xmem as larp},
};

const MAX_COPY_BYTES: u64 = 256 * 1024;
pub const MAX_ARCHIVED_SESSIONS: usize = 10;
const XZ_MEMORY_LIMIT: &str = "128MiB";

pub struct LaunchDiagnostics<'a> {
    pub port_name: &'a str,
    pub port_version: &'a str,
    pub package: &'a Path,
    pub game_dir: &'a Path,
    pub title_id: u32,
    pub save_root: &'a Path,
    pub proton_dir: &'a Path,
    pub mesa: &'a Path,
    pub compiler: &'a Path,
    pub console: ConsoleProfile,
    pub skip_intro: bool,
}

fn read_trimmed(path: &str) -> String {
    fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

fn distro_pretty_name() -> String {
    host::read_host_text("/etc/os-release")
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("PRETTY_NAME=")
                    .map(|value| value.trim().trim_matches('"').to_string())
            })
        })
        .unwrap_or_else(|| "Linux desconhecido".into())
}

fn gpu_summary() -> &'static str {
    match (larp::runtime::has_amd_gpu(), larp::runtime::has_nvidia_gpu()) {
        (true, true) => "AMD + NVIDIA",
        (true, false) => "AMD",
        (false, true) => "NVIDIA (modo experimental)",
        (false, false) => "desconhecida",
    }
}

fn display_summary() -> String {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if let Ok(wayland) = std::env::var("WAYLAND_DISPLAY")
        && !wayland.is_empty()
        && Path::new(&runtime_dir).join(&wayland).exists()
    {
        return format!("Wayland nativo ({wayland})");
    }
    if let Ok(display) = std::env::var("DISPLAY")
        && !display.is_empty()
    {
        return format!("X11 ({display})");
    }
    "nenhuma sessão gráfica detectada".into()
}

fn audio_summary() -> &'static str {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if Path::new(&runtime_dir).join("pulse/native").exists() {
        "PulseAudio/PipeWire (pulse/native)"
    } else {
        "pulse/native ausente"
    }
}

fn vulkan_mode_label(mesa: &Path) -> String {
    if mesa == Path::new(larp::runtime::SYSTEM_VULKAN_SENTINEL) {
        "Vulkan do sistema (NVIDIA proprietário ou NVK)".into()
    } else if mesa.to_string_lossy().contains("graphics-runtime/radv/") {
        format!(
            "Snapshot RADV isolado ({})",
            mesa.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("desconhecido")
        )
    } else if mesa.to_string_lossy().contains("system-radv") {
        "RADV do sistema".into()
    } else {
        mesa.display().to_string()
    }
}

pub fn format_launch_header(info: &LaunchDiagnostics<'_>) -> String {
    let kernel = read_trimmed("/proc/sys/kernel/osrelease");
    let proton_name = info
        .proton_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("desconhecido");
    let lines = [
        "================ SEN614 FUSION DIAGNOSTIC HEADER ================".to_string(),
        format!(
            "launcher: {} | arch={} | flatpak={}",
            crate::DISPLAY_NAME,
            std::env::consts::ARCH,
            host::inside_flatpak()
        ),
        format!("os: {} | kernel: {}", distro_pretty_name(), kernel),
        format!(
            "gpu: {} | vulkan: {}",
            gpu_summary(),
            vulkan_mode_label(info.mesa)
        ),
        format!(
            "display: {} | audio: {}",
            display_summary(),
            audio_summary()
        ),
        format!(
            "port: {} {} | console={} | skip_intro={}",
            info.port_name,
            info.port_version,
            info.console.as_arg(),
            info.skip_intro
        ),
        format!(
            "runtime: proton={} | d3dcompiler={}",
            proton_name,
            info.compiler.display()
        ),
        format!(
            "paths: package={} | game={} (title={:08X}) | saves={}",
            info.package.display(),
            info.game_dir.display(),
            info.title_id,
            info.save_root.display()
        ),
        "=================================================================".to_string(),
    ];
    format!("{}\n", lines.join("\n"))
}

pub fn ui_summary_lines(info: &LaunchDiagnostics<'_>, log_path: &Path) -> Vec<String> {
    let proton_name = info
        .proton_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("GE-Proton");
    vec![
        format!(
            "Ambiente: GPU {} | Vulkan: {} | {}",
            gpu_summary(),
            vulkan_mode_label(info.mesa),
            display_summary()
        ),
        format!(
            "Configuração: {} {} | {} | Proton: {} | pular abertura: {}",
            info.port_name,
            info.port_version,
            info.console.label(),
            proton_name,
            if info.skip_intro { "sim" } else { "não" }
        ),
        format!("Log detalhado: {}", log_path.display()),
    ]
}

/// Extracts high-signal lines (device detection, errors, device-removed, panics)
/// from a play log so the Fusion UI shows immediate diagnostic context.
pub fn extract_highlights(log_path: &Path) -> Vec<String> {
    let Ok(mut file) = File::open(log_path) else {
        return Vec::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if len > MAX_COPY_BYTES {
        let _ = file.seek(SeekFrom::Start(len - MAX_COPY_BYTES));
    }
    let mut raw = Vec::new();
    if file.read_to_end(&mut raw).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&raw);
    let mut device_line: Option<String> = None;
    let mut errors: Vec<String> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if device_line.is_none() && trimmed.contains("Found device:") {
            device_line = Some(trimmed.chars().take(240).collect());
        }
        let lower = trimmed.to_ascii_lowercase();
        let interesting = (lower.contains(" error ") && !lower.contains("in the line at the removal"))
            || lower.contains("host gpu failure")
            || lower.contains("device removed")
            || lower.contains("panic")
            || lower.contains("unrecognized compiler target")
            || lower.contains("found no audio output");
        if interesting {
            let short: String = trimmed.chars().take(260).collect();
            if errors.last() != Some(&short) {
                errors.push(short);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(dev) = device_line {
        out.push(dev);
    }
    let start = errors.len().saturating_sub(8);
    out.extend(errors.into_iter().skip(start));
    out
}

/// Removes personal home paths, usernames, hostnames, and credential-like fields
/// before the user pastes a log into an issue tracker or chat.
pub fn sanitize_for_sharing(
    raw: &str,
    game_dir: Option<&Path>,
    save_dir: Option<&Path>,
) -> String {
    let mut text = raw.to_string();
    let mut replacements: Vec<(String, &'static str)> = Vec::new();
    if let Some(path) = game_dir {
        replacements.push((path.display().to_string(), "<GAME>"));
    }
    if let Some(path) = save_dir {
        replacements.push((path.display().to_string(), "<SAVES>"));
    }
    replacements.push((paths::data_root().display().to_string(), "<FUSION_DATA>"));
    if let Ok(home) = std::env::var("HOME")
        && home.len() > 2
    {
        replacements.push((home, "<HOME>"));
    }
    replacements.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
    for (from, to) in replacements {
        if from.len() >= 2 {
            text = text.replace(&from, to);
        }
    }
    for key in ["USER", "LOGNAME"] {
        if let Ok(user) = std::env::var(key)
            && user.len() >= 3
            && !["root", "user", "fedora", "localhost", "linux"].contains(&user.as_str())
        {
            text = text.replace(&user, "<USER>");
        }
    }
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("authorization:")
            || lower.contains("cookie:")
            || lower.contains("password=")
            || lower.contains("token=")
            || lower.contains("secret=")
        {
            out.push_str("<REDACTED_LINE>\n");
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Strips ANSI escape sequences and carriage returns from a log line.
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        if ch == '\r' {
            continue;
        }
        out.push(ch);
    }
    out
}

/// Renames an active `play.full.log` to a unique timestamped path before
/// background `.log.xz` compression (adapted from v0.5.0 `log_copy.rs`).
pub fn stage_for_archive(active_full_log: &Path) -> Result<Option<PathBuf>> {
    if !active_full_log.is_file() {
        return Ok(None);
    }
    let dir = active_full_log
        .parent()
        .ok_or_else(|| LauncherError::Validation("Caminho de log sem diretório pai".into()))?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let pid = std::process::id();
    for seq in 0u32..1000 {
        let candidate = dir.join(format!("play-{ts:012}-{pid}-{seq:03}.full.log"));
        if !candidate.exists() && !candidate.with_extension("log.xz").exists() {
            fs::rename(active_full_log, &candidate)
                .map_err(|error| LauncherError::io(active_full_log, error))?;
            return Ok(Some(candidate));
        }
    }
    Ok(None)
}

/// Compresses a staged `.full.log` into `.log.xz` with a 128 MiB memory limit
/// and prunes archives beyond `max_keep` (oldest first).
pub fn compress_and_prune(staged_log: &Path, max_keep: usize) {
    let Some(dir) = staged_log.parent() else {
        return;
    };
    let stem = staged_log
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".full.log"));
    if let Some(stem) = stem {
        let compressed = dir.join(format!("{stem}.log.xz"));
        let status = host::command("/usr/bin/xz")
            .args([
                "-z",
                "-f",
                "-T1",
                &format!("--memlimit-compress={XZ_MEMORY_LIMIT}"),
                "-c",
            ])
            .arg(staged_log)
            .stdin(Stdio::null())
            .stdout(
                File::create(&compressed)
                    .map(Stdio::from)
                    .unwrap_or_else(|_| Stdio::null()),
            )
            .stderr(Stdio::null())
            .status();
        if status.is_ok_and(|s| s.success()) && compressed.is_file() {
            let _ = fs::remove_file(staged_log);
        } else {
            let _ = fs::remove_file(&compressed);
        }
    }
    prune_archives(dir, max_keep);
}

pub fn prune_archives(dir: &Path, max_keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut archives: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| {
                    n.starts_with("play-") && (n.ends_with(".log.xz") || n.ends_with(".log"))
                })
        })
        .map(|path| {
            let modified = path
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            (modified, path)
        })
        .collect();
    archives.sort_by_key(|(modified, _)| *modified);
    while archives.len() > max_keep {
        let (_, oldest) = archives.remove(0);
        let _ = fs::remove_file(oldest);
    }
}

pub fn spawn_background_archive(active_full_log: &Path) {
    if let Ok(Some(staged)) = stage_for_archive(active_full_log) {
        std::thread::spawn(move || {
            compress_and_prune(&staged, MAX_ARCHIVED_SESSIONS);
        });
    }
}

/// Synchronously stages, compresses to `.log.xz`, and prunes old archives so
/// the archive is guaranteed to complete before the launcher exits.
pub fn archive_now(active_full_log: &Path) {
    if let Ok(Some(staged)) = stage_for_archive(active_full_log) {
        compress_and_prune(&staged, MAX_ARCHIVED_SESSIONS);
    } else if let Some(dir) = active_full_log.parent() {
        prune_archives(dir, MAX_ARCHIVED_SESSIONS);
    }
}

fn read_log_tail(path: &Path) -> Result<String> {
    if path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(".xz"))
    {
        let output = host::command("/usr/bin/xz")
            .args(["-dc", "--"])
            .arg(path)
            .output()
            .map_err(|error| {
                LauncherError::Validation(format!("Falha ao descompactar log: {error}"))
            })?;
        if !output.status.success() {
            return Err(LauncherError::Validation(
                "Não foi possível descompactar o arquivo de log (.xz).".into(),
            ));
        }
        let bytes = if output.stdout.len() as u64 > MAX_COPY_BYTES {
            let start = output.stdout.len() - MAX_COPY_BYTES as usize;
            &output.stdout[start..]
        } else {
            &output.stdout[..]
        };
        return Ok(String::from_utf8_lossy(bytes).into_owned());
    }
    let mut file = File::open(path).map_err(|error| LauncherError::io(path, error))?;
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut prefix = String::new();
    if len > MAX_COPY_BYTES {
        file.seek(SeekFrom::Start(len - MAX_COPY_BYTES))
            .map_err(|error| LauncherError::io(path, error))?;
        prefix = format!(
            "[sen614-fusion] log truncado para os últimos {} KiB de {} KiB\n",
            MAX_COPY_BYTES / 1024,
            len / 1024
        );
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|error| LauncherError::io(path, error))?;
    Ok(format!("{prefix}{}", String::from_utf8_lossy(&bytes)))
}

pub fn latest_lmb_log_sanitized(
    game_dir: Option<&Path>,
    save_dir: Option<&Path>,
) -> Result<(PathBuf, String)> {
    let dir = paths::data_root().join("logs").join(lmb::contract::PORT_ID);
    let active = dir.join("play.full.log");
    let latest = if active.is_file() {
        active
    } else {
        let mut entries: Vec<(SystemTime, PathBuf)> = fs::read_dir(&dir)
            .map_err(|error| LauncherError::io(&dir, error))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| {
                        n.starts_with("play-")
                            && (n.ends_with(".log") || n.ends_with(".log.xz"))
                    })
            })
            .map(|path| {
                let modified = path
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH);
                (modified, path)
            })
            .collect();
        entries.sort_by_key(|(modified, _)| *modified);
        entries
            .pop()
            .map(|(_, path)| path)
            .ok_or_else(|| {
                LauncherError::Validation(
                    "Nenhum log de execução (play.full.log / play-*.log.xz) encontrado ainda."
                        .into(),
                )
            })?
    };
    let raw = strip_ansi(&read_log_tail(&latest)?);
    let sanitized = sanitize_for_sharing(&raw, game_dir, save_dir);
    Ok((latest, sanitized))
}

pub fn open_lmb_logs_folder() -> Result<()> {
    let dir = paths::data_root().join("logs").join(lmb::contract::PORT_ID);
    fs::create_dir_all(&dir).map_err(|error| LauncherError::io(&dir, error))?;
    let mut cmd = host::command("/usr/bin/xdg-open");
    cmd.arg(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn().map_err(|error| {
        LauncherError::Validation(format!("Não foi possível abrir a pasta de logs: {error}"))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_redacts_paths_and_secrets() {
        let raw = "game=/mnt/ssd/GTA6\nsaves=/mnt/ssd/saves\nAuthorization: Bearer secret123\nok line\n";
        let clean = sanitize_for_sharing(
            raw,
            Some(Path::new("/mnt/ssd/GTA6")),
            Some(Path::new("/mnt/ssd/saves")),
        );
        assert!(clean.contains("game=<GAME>"));
        assert!(clean.contains("saves=<SAVES>"));
        assert!(!clean.contains("secret123"));
        assert!(clean.contains("<REDACTED_LINE>"));
        assert!(clean.contains("ok line"));
    }
}
