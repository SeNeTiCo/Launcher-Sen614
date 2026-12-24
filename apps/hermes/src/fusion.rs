use crate::{
    error::{LauncherError, Result},
    services::{host, processes},
};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const FUSION_BINARY: &str = "sen614-fusion";
pub const FUSION_APP_ID: &str = "io.github.senetico.Sen614";
/// Fusion opened from Hermes stays silent so only Hermes' music plays.
pub const FUSION_NO_MUSIC_ARG: &str = "--no-music";

/// Builds the command used to open Fusion.
///
/// Outside Flatpak, Hermes launches the sibling `sen614-fusion` binary from
/// the same target directory. Inside Flatpak, it starts a separate Flatpak app
/// instance of the same package on the host (`--command=sen614-fusion`), so
/// closing or crashing Hermes does not take Fusion's sandbox/process with it.
fn launch_command(current_exe: &Path, inside_flatpak: bool) -> Result<Command> {
    if inside_flatpak {
        let mut command = processes::command("/usr/bin/flatpak-spawn");
        command.args([
            "--host",
            "/usr/bin/flatpak",
            "run",
            &format!("--command={FUSION_BINARY}"),
            FUSION_APP_ID,
            FUSION_NO_MUSIC_ARG,
        ]);
        return Ok(command);
    }
    let sibling = sibling_binary(current_exe)?;
    let mut command = processes::command(sibling);
    command.arg(FUSION_NO_MUSIC_ARG);
    Ok(command)
}

fn sibling_binary(current_exe: &Path) -> Result<PathBuf> {
    let directory = current_exe.parent().ok_or_else(|| {
        LauncherError::Validation("Não foi possível localizar a pasta do Hermes".into())
    })?;
    let sibling = directory.join(FUSION_BINARY);
    if !sibling.is_file() {
        return Err(LauncherError::Validation(format!(
            "Fusion não encontrado ao lado do Hermes ({}). Compile o workspace com `cargo build --workspace`.",
            sibling.display()
        )));
    }
    Ok(sibling)
}

pub fn launch() -> Result<()> {
    let current = std::env::current_exe().map_err(|error| {
        LauncherError::Validation(format!("Executável do Hermes inválido: {error}"))
    })?;
    let mut command = launch_command(&current, host::inside_flatpak())?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.spawn().map_err(|error| {
        LauncherError::Validation(format!("Falha ao iniciar o Fusion: {error}"))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_launch_uses_the_sibling_fusion_binary() {
        let temp =
            std::env::temp_dir().join(format!("sen614-fusion-launch-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        let hermes = temp.join("victory-xmem-launcher");
        let fusion = temp.join(FUSION_BINARY);
        std::fs::write(&hermes, b"hermes").unwrap();
        std::fs::write(&fusion, b"fusion").unwrap();

        let command = launch_command(&hermes, false).unwrap();
        assert_eq!(command.get_program(), fusion.as_os_str());
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, [FUSION_NO_MUSIC_ARG]);

        std::fs::remove_file(&fusion).unwrap();
        assert!(launch_command(&hermes, false).is_err());
        std::fs::remove_dir_all(&temp).unwrap();
    }

    #[test]
    fn flatpak_launch_requests_a_separate_app_instance_on_the_host() {
        let command = launch_command(Path::new("/app/bin/victory-xmem-launcher"), true).unwrap();
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(command.get_program(), "/usr/bin/flatpak-spawn");
        assert_eq!(
            args,
            [
                "--host",
                "/usr/bin/flatpak",
                "run",
                "--command=sen614-fusion",
                "io.github.senetico.Sen614",
                FUSION_NO_MUSIC_ARG,
            ]
        );
    }
}
