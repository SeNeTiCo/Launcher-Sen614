use std::{
    fs,
    path::{Path, PathBuf},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{host, paths, processes, tools},
};

const RUST_VERSIONS: [(&str, bool); 2] = [("1.98.1", true), ("1.100.1", false)];

fn components_ready(root: &Path, version: &str, windows: bool) -> bool {
    let manifest = root.join(format!(
        "toolchains/rustup/toolchains/{version}-x86_64-unknown-linux-gnu/lib/rustlib/components"
    ));
    let Ok(text) = fs::read_to_string(&manifest) else {
        return false;
    };
    let components_ok = ["rustfmt", "clippy", "rust-docs"]
        .iter()
        .all(|item| text.lines().any(|line| line.starts_with(item)));
    let windows_ok = !windows
        || root
            .join(format!(
                "toolchains/rustup/toolchains/{version}-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-pc-windows-msvc/lib"
            ))
            .is_dir();
    components_ok && windows_ok
}

pub fn validate(root: &Path) -> Result<()> {
    for binary in ["toolchains/cargo/bin/cargo", "toolchains/cargo/bin/rustup"] {
        let path = root.join(binary);
        if !path.is_file() {
            return Err(LauncherError::Validation(format!(
                "Toolchain Rust ausente: {binary}"
            )));
        }
    }
    for (version, windows) in RUST_VERSIONS {
        if !components_ready(root, version, windows) {
            return Err(LauncherError::Validation(format!(
                "Toolchain Rust {version} incompleta ou sem componentes/target"
            )));
        }
    }
    Ok(())
}

pub fn install_args(version: &str, windows: bool) -> Vec<String> {
    let mut args = vec![
        "toolchain".into(),
        "install".into(),
        version.into(),
        "--profile".into(),
        "minimal".into(),
        "--component".into(),
        "rustfmt".into(),
        "--component".into(),
        "clippy".into(),
        "--component".into(),
        "rust-docs".into(),
    ];
    if windows {
        args.push("--target".into());
        args.push("x86_64-pc-windows-msvc".into());
    }
    args
}

fn envs(root: &Path) -> Vec<(&'static str, String)> {
    vec![
        (
            "CARGO_HOME",
            root.join("toolchains/cargo").display().to_string(),
        ),
        (
            "RUSTUP_HOME",
            root.join("toolchains/rustup").display().to_string(),
        ),
        ("HOME", paths::home().display().to_string()),
    ]
}

pub fn ensure(root: &Path, progress: &dyn Fn(&str), log: &Path) -> Result<PathBuf> {
    let rustup_init = tools::ensure_rustup_init(progress, log)?;
    let cargo_home = root.join("toolchains/cargo");
    let rustup_home = root.join("toolchains/rustup");
    fs::create_dir_all(&cargo_home).map_err(|error| LauncherError::io(&cargo_home, error))?;
    fs::create_dir_all(&rustup_home).map_err(|error| LauncherError::io(&rustup_home, error))?;
    let envs = envs(root);
    if !cargo_home.join("bin/rustup").is_file() || !cargo_home.join("bin/cargo").is_file() {
        progress("Preparando Rustup/Cargo do Xmem");
        let mut command = host::env_command(&rustup_init, &envs);
        command.args([
            "-y",
            "--no-modify-path",
            "--profile",
            "minimal",
            "--default-toolchain",
            "1.98.1",
        ]);
        processes::run(&mut command, log)?;
    }
    for (version, windows) in RUST_VERSIONS {
        if components_ready(root, version, windows) {
            continue;
        }
        progress(&format!("Preparando Rust {version}"));
        let rustup = cargo_home.join("bin/rustup");
        if !rustup.is_file() {
            return Err(LauncherError::Validation(
                "Rustup não criou os proxies de Cargo/Rust".into(),
            ));
        }
        let mut command = host::env_command(&rustup, &envs);
        command.args(install_args(version, windows));
        processes::run(&mut command, log)?;
    }
    validate(root)?;
    Ok(cargo_home.join("bin"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolchain_install_arguments_match_v1_components_and_windows_target() {
        let args = install_args("1.98.1", true);
        assert_eq!(&args[..3], ["toolchain", "install", "1.98.1"]);
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--target", "x86_64-pc-windows-msvc"])
        );
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--component", "rustfmt"])
        );
        let args = install_args("1.100.1", false);
        assert!(!args.iter().any(|arg| arg == "--target"));
    }

    #[test]
    fn validation_requires_all_versions_components_and_windows_target() {
        let root =
            std::env::temp_dir().join(format!("sen614-xmem-toolchains-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for file in ["toolchains/cargo/bin/cargo", "toolchains/cargo/bin/rustup"] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"x").unwrap();
        }
        for (version, windows) in RUST_VERSIONS {
            let base = root.join(format!(
                "toolchains/rustup/toolchains/{version}-x86_64-unknown-linux-gnu/lib/rustlib"
            ));
            fs::create_dir_all(&base).unwrap();
            fs::write(base.join("components"), "rustfmt\nclippy\nrust-docs\n").unwrap();
            if windows {
                fs::create_dir_all(base.join("x86_64-pc-windows-msvc/lib")).unwrap();
            }
        }
        validate(&root).unwrap();
        fs::remove_dir_all(root.join("toolchains/rustup/toolchains/1.98.1-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-pc-windows-msvc")).unwrap();
        assert!(validate(&root).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
