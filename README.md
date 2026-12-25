# Sen614 0.9.0 "Hermes"

**English** | [Português (Brasil)](README.pt-BR.md)

**Sen614 0.9.0 "Hermes" and the "Super Saiyajin 2" Fusion for Fedora Linux with an AMD GPU.**

Install, launch, and update your ports through an interface in Portuguese or English. Use installations and saves you already have, and adjust graphics through each port's own menu.

[▶ Watch Fusion in action](https://youtu.be/exh24Iy06N4) · [Downloads](https://github.com/SeNeTiCo/launcher-Sen614/releases) · [Support on Ko-fi](https://ko-fi.com/senetico) · [Release notes](docs/releases/0.9.0.md)

## What you can do

- Manage Xmem and LarpCity in one app, with separate installations, saves, and logs by default.
- Install through the launcher or select an existing compatible installation.
- Update ports and return to the previous version on supported managed installations.
- Choose stable or test releases for LarpCity.
- Save a working combination of LarpCity graphics components and restore it later.
- Export diagnostics to help investigate problems.

Sen614 uses graphics components within the ports' environment without replacing your system Mesa driver.

**More consistent frames in LarpCity:** in the developer's tests on Fedora KDE 45 with an AMD GPU, reusing Xmem's graphics base through Fusion improved frame consistency. To the developer, the gameplay feel recalls the PS3 experience.

Results may vary with hardware, scene, and graphics settings.

## Compatibility and observed usage

Sen614 targets **Fedora Linux x86_64 with an AMD GPU**. You must supply your own legally obtained local copy of the game.

The launcher displays a warning on computers with less than **24 GiB of RAM**, but does not prevent execution. This value is a reference, not a validated minimum requirement.

These values were observed in the developer's test:

| Item | Test result |
|---|---|
| **System** | Fedora KDE 45 |
| **GPU** | AMD |
| **Graphics settings** | Series X preset, high quality |
| **Reported memory (Commit)** | Approximately **6.9 GB** |
| **VRAM** | Approximately **10.6 GB** |

These values represent usage observed during the test, not minimum hardware requirements.

The Commit value is the performance monitor reading and does not necessarily represent physical RAM usage. Also consider the memory used by the operating system and other applications.

### Test environment

- **Version 0.0.1:** the installation process was tested on a clean Fedora KDE 45 environment containing only the system's default applications, ChatGPT, and OBS Studio.
- **Version 0.9.0 "Hermes" / "Super Saiyajin 2":** adds the integrated Fusion, Portuguese/English switching in Fusion, the Sen614 icon and legal copy confirmation.

## Download and first steps

**[Download Sen614 0.9.0 "Hermes"](https://github.com/SeNeTiCo/launcher-Sen614/releases)**

1. On the Releases page, download `Sen614.flatpak`.
2. Open the file from your **Downloads** folder in Dolphin. If prompted, choose **Execute**.
3. If the file lacks permission to run, right-click it, open **Properties → Permissions**, allow execution, and open the file again.

Run the launcher as your regular user, without `sudo`.

### Inside the launcher

1. Install the compatible Xmem base through the launcher if it is not already installed.
2. Choose **Xmem** or **LarpCity**.
3. Install the port through the app or use **Configure this port** to select an existing installation.
4. Select the game folder and, optionally, an existing save folder.
5. Authorize installation of required packages when prompted.
6. Launch the port and adjust graphics through its menu.

**Important:** Fusion uses Xmem's graphics base to run LarpCity. You therefore need to install this base before using LarpCity, even if you already have the port installed.

If you do not have LarpCity yet, Sen614 itself allows you to install it after preparing the Xmem base.

## Before you start

- Manual LarpCity installations are updated outside the launcher. LarpCity uninstall and reinstall actions are not yet available.
- Managed LarpCity updates preserve the previous version and a recovery copy of saves when present. Returning to the previous version does not automatically restore saves.
- Controller compatibility depends on the port and its components.
- Computers with multiple GPUs may need additional adjustments.
- External or encrypted drives must be mounted and unlocked before selecting files.

## Need help?

Export diagnostics through the launcher and review the file before sharing it.

If information is missing, check the original local log. Do not publish saves or raw logs that may contain personal data.

## Support development

Enjoying Sen614? You can support continued development on [Ko-fi](https://ko-fi.com/senetico).

Every contribution is voluntary.

<details>
<summary>Technical details and building from source</summary>

### Open from a terminal (optional)

From your download folder, run these commands as your regular user, without `sudo`.

```bash
chmod +x ./Sen614-0.9.0-fedora-x86_64
./Sen614-0.9.0-fedora-x86_64
```

### Technical requirements

- The launcher accepts Fedora `x86_64` and checks for an AMD GPU.
- The CPU must support `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `movbe`, `xsave`, `sse4_2`, `ssse3`, `popcnt`, and `cx16`.
- The warning below 24 GiB of RAM uses the reference machine for comparison and does not block execution.
- An active user `systemd` session is required. Missing packages are installed through Polkit with authorization.
- LarpCity uses X11 or XWayland with valid `DISPLAY` and `XAUTHORITY`. The current script uses `/dev/dri/renderD128`.
- Manual LarpCity installations require the Linux FULL package, including `bin/larp.exe` and `bin/fsr`.
- The managed environment uses private GE-Proton and Mesa RADV. Previous selections or a combination marked as working can be restored.
- Fusion uses Xmem's graphics base to run LarpCity.
- Some Xmem base components reference revision `6d35379e9622b490ffcd1ff6b77da212c4554aa5`. An arbitrary revision does not guarantee a compatible base.
- Hermes data is stored in `~/.local/share/sen614` and Fusion data in `~/.local/share/sen614-fusion`. Legacy Xmem installations in `~/.local/share/victory-xmem-launcher` continue to be adopted.
- Optional integrations: `ffplay` for music, MangoHud on supported launch paths, and `wl-copy` on Wayland.

### Building from source

Sen614 is developed in Rust with Iced.

If you downloaded `Sen614.flatpak`, the launcher is ready to open and you do not need to perform this step.

To build Sen614 on Fedora, use Rust **1.100.1** as specified in `rust-toolchain.toml` and run this command from the project directory:

```bash
cargo build --release --locked --workspace
```

The workspace build produces `target/release/victory-xmem-launcher` (Hermes) and `target/release/sen614-fusion` (Fusion).

To open the launcher you built, run it as your regular user:

```bash
./target/release/victory-xmem-launcher
./target/release/sen614-fusion
```

Preparing the components required to run the ports is a separate step from building the launcher.

</details>

## Notices and license

Sen614 is an independent project and is not affiliated with hardware vendors, game publishers, or port maintainers.

The launcher does not encourage or support piracy. It does not download, host, distribute, or include game files, game cryptographic keys, or console firmware.

Sen614's own code does not implement key acquisition, game decryption, or DRM circumvention. Original game files are accessed read-only during execution.

Ports and updates run external code with user permissions. The launcher does not provide complete user-account isolation.

See the [Terms of Use](TERMS_OF_USE.md), [Disclaimer](DISCLAIMER.md), and [Security Review](docs/SECURITY-REVIEW.md).

Sen614's original code is licensed under the [Apache License 2.0](LICENSE). Third-party components retain their own licenses.

See [NOTICE](NOTICE) and the [third-party licenses](THIRD_PARTY_LICENSES.txt).
