use std::process::Command;

/// Detect only; never run a package manager or the discovered executable.
pub fn available() -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            dir.join("mangohud")
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

/// Enables the system MangoHud only for a game launch. No MangoHud files are
/// installed or edited by the launcher. Keep the user's configured hotkey and
/// always position the overlay at the top-right for launches from this app.
pub fn apply(command: &mut Command) {
    if !available() {
        command.env("MANGOHUD", "0");
        return;
    }
    command.env("MANGOHUD", "1");
    command.env(
        "MANGOHUD_CONFIG",
        // Custom GOverlay layouts may contain no enabled metrics. Explicitly
        // request FPS while retaining the user's toggle key and other settings.
        "read_cfg,fps,position=top-right",
    );
}
