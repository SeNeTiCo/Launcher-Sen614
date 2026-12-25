//! Installs local desktop entries and icons for non-Flatpak builds so the
//! window manager can resolve the Sen614 icon by Wayland `application_id`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{APP_ICON, APP_ICON_64, APP_ICON_128, APP_ICON_256};

const HERMES_ID: &str = "io.github.senetico.Sen614";
const FUSION_ID: &str = "io.github.senetico.Sen614.Fusion";

fn escape_exec(path: &Path) -> String {
    let text = path.to_string_lossy();
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`");
    format!("\"{escaped}\"")
}

fn desktop_entry(title: &str, exec: &Path, icon: &str, comment: &str, comment_en: &str) -> String {
    let exec = escape_exec(exec);
    format!(
        "[Desktop Entry]\nType=Application\nName={title}\nComment={comment}\nComment[en]={comment_en}\nExec={exec}\nIcon={icon}\nTerminal=false\nCategories=Game;Utility;\nStartupNotify=true\nStartupWMClass={icon}\n"
    )
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> std::io::Result<bool> {
    if fs::read(path).is_ok_and(|current| current == bytes) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)?;
    Ok(true)
}

fn refresh_desktop_caches() {
    for (program, args) in [
        ("/usr/bin/kbuildsycoca6", vec!["--noincremental"]),
        ("/usr/bin/update-desktop-database", vec![]),
    ] {
        if !Path::new(program).is_file() {
            continue;
        }
        let mut command = Command::new(program);
        command
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if program.contains("update-desktop-database")
            && let Some(home) = std::env::var_os("HOME")
        {
            command.arg(PathBuf::from(home).join(".local/share/applications"));
        }
        let _ = command.spawn();
    }
}

/// Writes/updates the local `.desktop` entries and Sen614 icons for local
/// builds. Flatpak installs these files itself and is left untouched.
pub fn ensure_local_integration() {
    if std::env::var_os("FLATPAK_ID").is_some() {
        return;
    }
    let Some(home) = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    else {
        return;
    };
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(bin_dir) = exe.parent() else {
        return;
    };
    if let Ok(true) = ensure_local_integration_at(&home, bin_dir) {
        refresh_desktop_caches();
    }
}

fn ensure_local_integration_at(home: &Path, bin_dir: &Path) -> std::io::Result<bool> {
    let version = env!("CARGO_PKG_VERSION");
    let hermes_title = format!("Sen614 {version} \"Hermes\"");
    let fusion_title = format!("Sen614 {version} \"Super Saiyajin 2\"");
    let applications = home.join(".local/share/applications");
    let icons = home.join(".local/share/icons/hicolor");
    let hermes_exec = bin_dir.join("victory-xmem-launcher");
    let fusion_exec = bin_dir.join("sen614-fusion");
    let hermes_desktop = desktop_entry(
        &hermes_title,
        &hermes_exec,
        HERMES_ID,
        "Instalador de dependências e ports com launchers próprios",
        "Installer for dependencies and ports with their own launchers",
    );
    let fusion_desktop = desktop_entry(
        &fusion_title,
        &fusion_exec,
        HERMES_ID,
        "Ports antigos e adaptados executados pelo modo Fusion",
        "Legacy and adapted ports run through Fusion mode",
    );
    let mut changed = write_if_changed(
        &applications.join(format!("{HERMES_ID}.desktop")),
        hermes_desktop.as_bytes(),
    )?;
    changed |= write_if_changed(
        &applications.join(format!("{FUSION_ID}.desktop")),
        fusion_desktop.as_bytes(),
    )?;
    for (size, bytes) in [
        ("256x256", APP_ICON_256),
        ("192x192", APP_ICON),
        ("128x128", APP_ICON_128),
        ("64x64", APP_ICON_64),
    ] {
        changed |= write_if_changed(
            &icons
                .join(size)
                .join("apps")
                .join(format!("{HERMES_ID}.png")),
            bytes,
        )?;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_integration_writes_desktop_entries_and_icons_idempotently() {
        let root = std::env::temp_dir().join(format!(
            "sen614-desktop-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let bin = root.join("bin with spaces");
        ensure_local_integration_at(&root, &bin).unwrap();
        let hermes = fs::read_to_string(
            root.join(".local/share/applications/io.github.senetico.Sen614.desktop"),
        )
        .unwrap();
        assert!(hermes.contains("Name=Sen614 "));
        assert!(hermes.contains("\"Hermes\""));
        assert!(hermes.contains("Icon=io.github.senetico.Sen614"));
        assert!(hermes.contains("StartupWMClass=io.github.senetico.Sen614"));
        assert!(hermes.contains("bin with spaces/victory-xmem-launcher\""));
        let fusion = fs::read_to_string(
            root.join(".local/share/applications/io.github.senetico.Sen614.Fusion.desktop"),
        )
        .unwrap();
        assert!(fusion.contains("Super Saiyajin 2"));
        assert!(fusion.contains("Icon=io.github.senetico.Sen614"));
        assert!(fusion.contains("StartupWMClass=io.github.senetico.Sen614"));
        assert_eq!(
            fs::read(
                root.join(".local/share/icons/hicolor/192x192/apps/io.github.senetico.Sen614.png")
            )
            .unwrap(),
            APP_ICON
        );
        ensure_local_integration_at(&root, &bin).unwrap();
        let _ = fs::remove_dir_all(&root);
    }
}
