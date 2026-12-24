//! Native folder picker executed on the host (also works inside Flatpak).

use std::{
    ffi::OsString,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Stdio,
};

use sen614_core::{
    error::{LauncherError, Result},
    services::host,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickerKind {
    Zenity,
    Kdialog,
}

struct Invocation {
    program: PathBuf,
    args: Vec<OsString>,
}

fn preferred_kinds(desktop: Option<&str>) -> [PickerKind; 2] {
    let desktop = desktop.unwrap_or_default().to_ascii_lowercase();
    if desktop.contains("kde") || desktop.contains("plasma") {
        [PickerKind::Kdialog, PickerKind::Zenity]
    } else {
        [PickerKind::Zenity, PickerKind::Kdialog]
    }
}

fn program_name(kind: PickerKind) -> &'static str {
    match kind {
        PickerKind::Zenity => "zenity",
        PickerKind::Kdialog => "kdialog",
    }
}

fn resolve_host_program(name: &str) -> Option<PathBuf> {
    let output = host::command("/usr/bin/sh")
        .args(["-c", "command -v -- \"$1\"", "sen614-picker", name])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path = PathBuf::from(String::from_utf8(output.stdout).ok()?.trim());
    path.is_absolute().then_some(path)
}

fn build_invocation(
    kind: PickerKind,
    program: PathBuf,
    title: &str,
    start: Option<&Path>,
) -> Invocation {
    let mut args = Vec::new();
    match kind {
        PickerKind::Zenity => {
            args.push("--file-selection".into());
            args.push("--directory".into());
            args.push("--title".into());
            args.push(title.into());
            if let Some(start) = start {
                let mut dir = start.as_os_str().to_os_string();
                if !dir.as_bytes().ends_with(b"/") {
                    dir.push("/");
                }
                args.push("--filename".into());
                args.push(dir);
            }
        }
        PickerKind::Kdialog => {
            args.push("--title".into());
            args.push(title.into());
            args.push("--getexistingdirectory".into());
            if let Some(start) = start {
                args.push(start.into());
            }
        }
    }
    Invocation { program, args }
}

fn parse_selection(stdout: &[u8]) -> Result<Option<PathBuf>> {
    let text = std::str::from_utf8(stdout).map_err(|_| {
        LauncherError::Validation("O seletor de pastas retornou um caminho inválido.".into())
    })?;
    let path = text.trim_end_matches(['\r', '\n']);
    if path.is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(path);
    if !path.is_absolute() {
        return Err(LauncherError::Validation(
            "O seletor de pastas retornou um caminho inválido.".into(),
        ));
    }
    Ok(Some(path))
}

/// Opens the system folder chooser on the host. Returns `Ok(None)` when the
/// user cancels the dialog.
pub fn pick_folder(title: &str, start: Option<&Path>) -> Result<Option<PathBuf>> {
    let kinds = preferred_kinds(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref());
    let Some((kind, program)) = kinds
        .iter()
        .find_map(|kind| resolve_host_program(program_name(*kind)).map(|path| (*kind, path)))
    else {
        return Err(LauncherError::Validation(
            "Nenhum seletor de pastas encontrado no sistema. Instale zenity ou kdialog, ou informe o caminho manualmente.".into(),
        ));
    };
    let invocation = build_invocation(kind, program, title, start);
    let output = host::command(&invocation.program)
        .args(&invocation.args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| {
            LauncherError::Validation(format!(
                "Não foi possível abrir o seletor de pastas: {error}"
            ))
        })?;
    if output.status.success() {
        return parse_selection(&output.stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let detail = stderr.trim();
    if output.status.code() == Some(1) && detail.is_empty() {
        return Ok(None);
    }
    let message = if detail.is_empty() {
        format!(
            "O seletor de pastas falhou (código {:?}).",
            output.status.code()
        )
    } else {
        format!(
            "O seletor de pastas falhou: {}",
            detail.chars().take(300).collect::<String>()
        )
    };
    Err(LauncherError::Validation(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(invocation: &Invocation) -> Vec<String> {
        invocation
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn invocations_keep_title_and_start_directory_as_separate_arguments() {
        let start = Path::new("/home/user/Minhas pastas/7952987A");
        let zenity = build_invocation(
            PickerKind::Zenity,
            PathBuf::from("/usr/bin/zenity"),
            "Escolher pasta",
            Some(start),
        );
        assert_eq!(zenity.program, PathBuf::from("/usr/bin/zenity"));
        assert_eq!(
            args(&zenity),
            [
                "--file-selection",
                "--directory",
                "--title",
                "Escolher pasta",
                "--filename",
                "/home/user/Minhas pastas/7952987A/",
            ]
        );
        let kdialog = build_invocation(
            PickerKind::Kdialog,
            PathBuf::from("/usr/bin/kdialog"),
            "Escolher pasta",
            Some(start),
        );
        assert_eq!(
            args(&kdialog),
            [
                "--title",
                "Escolher pasta",
                "--getexistingdirectory",
                "/home/user/Minhas pastas/7952987A",
            ]
        );
        let without_start = build_invocation(
            PickerKind::Zenity,
            PathBuf::from("/usr/bin/zenity"),
            "Escolher pasta",
            None,
        );
        assert!(!args(&without_start).contains(&"--filename".to_string()));
    }

    #[test]
    fn selection_parser_handles_newlines_empty_and_relative_paths() {
        assert_eq!(
            parse_selection(b"/home/user/Downloads\n").unwrap(),
            Some(PathBuf::from("/home/user/Downloads"))
        );
        assert_eq!(parse_selection(b"\n").unwrap(), None);
        assert!(parse_selection(b"relative/path\n").is_err());
        assert!(parse_selection(&[0xff]).is_err());
    }

    #[test]
    fn plasma_prefers_kdialog_and_other_desktops_prefer_zenity() {
        assert_eq!(
            preferred_kinds(Some("KDE")),
            [PickerKind::Kdialog, PickerKind::Zenity]
        );
        assert_eq!(
            preferred_kinds(Some("GNOME")),
            [PickerKind::Zenity, PickerKind::Kdialog]
        );
        assert_eq!(
            preferred_kinds(None),
            [PickerKind::Zenity, PickerKind::Kdialog]
        );
    }
}
