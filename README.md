# Sen614

**English** | [Português (Brasil)](README.pt-BR.md)

An independent, open-source graphical launcher written in Rust with Iced for **VIctory-xmem (Xmem)** and **LarpCity**, currently supported on **Fedora Linux x86_64 with an AMD GPU**.

The application interface supports **English and Portuguese (Brazil)**.

**Video demonstration:** [Watch Sen614 on YouTube](https://www.youtube.com/watch?v=xguVZ6WAhfA).

> **Anti-piracy and legal notice**
>
> - Sen614 does not encourage or support piracy. It does not download, host, distribute, or include game files, ROMs, ISOs, game cryptographic keys, or console firmware.
> - Users must provide their own legally obtained local game files. **Original game files are accessed read-only during execution.**
> - Sen614’s own code does not implement key acquisition, game decryption, or DRM circumvention.
> - External ports and runtimes are separate projects with their own licenses and terms.
> - Sen614 is not affiliated with hardware vendors, game publishers, or external port maintainers.
>
> See [Terms of Use](TERMS_OF_USE.md), [Disclaimer](DISCLAIMER.md), and [Notice](NOTICE).

## Supported ports

Both ports are available in the same launcher, each with its own card and **Configure this port** screen.

Installations, saves, caches, prefixes, and logs use separate per-port locations by default. Runtime components can be shared, and users may explicitly select existing installation or save directories.

### VIctory-xmem

- Launcher-managed installation or selection of an existing compatible installation.
- Direct updates from the official repository.
- Previous-version rollback.
- Executable removal and rebuilding while preserving dependencies and user data.

### LarpCity

Integrated starting with **`v1.3.1-linux-rc.4 — Linux/Proton`**, using the official **Linux FULL** package.

- Launcher-managed installation or manual selection of an existing Linux FULL installation.
- Independent stable and test update channels.
- Previous-version rollback for managed installations.
- Selection of an existing save directory.
- Per-port graphics runtime management.

Manual installations must contain `bin/larp.exe` and the Linux FULL components, including `bin/fsr`.

**Manual LarpCity installations are updated externally.** The launcher’s version update and rollback actions apply to managed installations. LarpCity uninstall and reinstall actions are not currently available.

## Graphics and runtime management

The managed environment uses private **GE-Proton and Mesa RADV** components without replacing the system Mesa driver. Existing Xmem installations retain their own runtime setup.

**Each port controls its graphics settings through its native menu.** The launcher does not impose graphics presets, upscaling quality, or FPS limits.

The LarpCity runtime panel allows users to:

- Adopt the RADV supplied by the Xmem base.
- Keep the currently selected RADV or follow the Xmem RADV.
- Restore the previous RADV.
- Check and update GE-Proton within the supported family.
- Restore the previous GE-Proton.
- Mark a runtime combination as working and restore that selection later.

RADV and GE-Proton selections can be restored independently. Components bundled with Proton are restored together with Proton.

**Important setup limitation:** LarpCity currently requires an already prepared, compatible Xmem runtime base. Its installer validates those components but does not provision the complete shared base independently.

Some baseline components currently reference Xmem revision `6d35379e9622b490ffcd1ff6b77da212c4554aa5`. Installing an arbitrary Xmem revision does not guarantee that these prerequisites are available.

## Updates and recovery

- Each port uses its own official update source.
- Updates include applicable origin, package structure, and integrity checks.
- Managed LarpCity releases are installed in separate version directories.
- The previous managed version is preserved for rollback.
- Managed LarpCity updates create a recovery copy of the selected save directory when present.

Port rollback restores the port version. Save backups are recovery copies; rolling back the port does not automatically replace the active saves.

Updates execute code supplied by external projects. Integrity checks do not guarantee that upstream code is free of security flaws.

## Requirements and compatibility

| Requirement | Details |
| --- | --- |
| **Operating system** | Fedora Linux `x86_64`. Validated on **Fedora KDE 45**. System compatibility checks currently reject other distributions. |
| **GPU** | AMD GPU detected on PCI. Required graphics features depend on the hardware, port, and runtime. |
| **CPU features** | `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `movbe`, `xsave`, `sse4_2`, `ssse3`, `popcnt`, `cx16`. |
| **Memory** | 24 GiB or more recommended. The launcher warns below 24,576 MiB. |
| **User session** | Run as a regular user with an active user `systemd` session. |
| **Package installation** | Missing Fedora packages are installed through Polkit with user authorization. |
| **Game files** | A legally obtained local copy supplied by the user. |
| **LarpCity graphics session** | X11 or XWayland, a valid `DISPLAY`, and an accessible `XAUTHORITY` file. |
| **LarpCity render device** | The current script uses `/dev/dri/renderD128`; systems with multiple GPUs may require additional adaptation. |
| **LarpCity runtime base** | The compatible Xmem runtime components described above must already be available. |

Testing used an existing Fedora environment, not a newly validated clean installation of this multiport version. Existing shared packages may affect the number of dependencies downloaded.

Controller devices are exposed to LarpCity’s isolated runtime. Device compatibility depends on the port and runtime; this does not guarantee support for every controller.

Optional integrations include `ffplay` for menu music, MangoHud for supported launch paths, and `wl-copy` for diagnostic file copying on Wayland.

## Download and installation

Release downloads are available from the [Sen614 Releases page](https://github.com/SeNeTiCo/launcher-Sen614/releases).

**Version 0.5.0:** see the [release notes](docs/releases/0.5.0.md). These changes have been compiled and tested locally. An AppImage containing these changes is not yet included; older AppImages do not contain the new features.

For an AppImage release:

```bash
chmod +x ./Sen614-*.AppImage
./Sen614-*.AppImage
```

Run the launcher as a regular user, without `sudo`.

### Xmem setup

1. Install the managed Xmem environment, or select an existing compatible installation.
2. Authorize missing Fedora packages when requested.
3. Select the local game directory when required.
4. Start the port and use its native menu for graphics settings.

Mount and unlock external or encrypted drives before selecting their directories.

### LarpCity setup

1. Ensure the compatible Xmem runtime base is already available.
2. Select the LarpCity card.
3. Install the managed Linux FULL package, or open **Configure this port** to select an existing installation.
4. Select the game directory and, optionally, an existing save directory.
5. Start LarpCity and configure graphics through its native menu.

LarpCity is not yet a fully independent first-installation path on a clean system.

Managed data is stored under `~/.local/share/victory-xmem-launcher`, or `$XDG_DATA_HOME/victory-xmem-launcher` when `XDG_DATA_HOME` is set. Manually selected installations and saves remain in their chosen locations.

## Logs and diagnostics

Each port has its own session logs. The launcher provides:

- Background compression with integrity verification.
- Limited retention of archived session logs.
- Filtered `.txt` diagnostic export during a session.
- FPS, frame-time, memory, and frame-generation records when emitted by the port.

**Known limitation:** the privacy filter can hide technical fields following certain file paths. Full diagnostic data remains in the original local log, either raw or archived.

Review exported diagnostics before sharing. Raw logs and saves should remain outside the public repository.

## Security scope

The launcher validates paths, resolves symbolic links in manual installation selection, and protects the selected game directory with a read-only mount during execution.

The LarpCity launch script uses fixed system tool paths and isolated Python execution.

These protections do not provide complete user-account isolation:

- Xmem preparation and update scripts run with the user’s permissions.
- LarpCity shares resources required for graphics and input, including X11/XWayland access.
- Manually selected executables remain code trusted by the user.
- External projects, runtimes, drivers, and system libraries have their own security risks.

See the [security review](docs/SECURITY-REVIEW.md) for the review scope and dependency notices.

## Building from source

The project uses Rust edition 2024. The repository’s `rust-toolchain.toml` specifies **Rust 1.100.1**.

```bash
cargo build --release --locked
```

Building the launcher does not automatically provision the complete runtime environment required by the ports.

## License and third-party components

Sen614’s original code is licensed under the **Apache License 2.0**.

See [LICENSE](LICENSE), [NOTICE](NOTICE), and [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Included libraries and assets retain their respective licenses, including:

- Iced, Serde, TOML, thiserror, quick-xml, regex, and rustix.
- Fira Sans — OFL-1.1.
- *Synth Wave by Alex*, by Alex McCulloch — CC0-1.0.

External projects orchestrated by the launcher include VIctory-xmem, LarpCity, GE-Proton, Mesa RADV, vkd3d-proton, xwin, DirectXShaderCompiler, DXVK, and FidelityFX SDK. Each project maintains its own license.
