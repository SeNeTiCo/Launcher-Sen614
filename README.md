# Sen614 v0.5.0 "Fusion"

**English** | [Português (Brasil)](README.pt-BR.md)

**VIctory-xmem (Xmem) and LarpCity in one launcher for Fedora Linux with an AMD GPU.**

Install, launch, and update your ports through an interface in English or Portuguese. Use installations and saves you already have, and adjust graphics through each port's own menu.

[▶ Watch Fusion in action](https://youtu.be/exh24Iy06N4) · [Downloads](https://github.com/SeNeTiCo/launcher-Sen614/releases) · [Support on Ko-fi](https://ko-fi.com/senetico)

## What you can do

- Manage Xmem and LarpCity in one app, with separate installations, saves, and logs by default.
- Install through the launcher or select an existing compatible installation.
- Update ports and return to the previous version on supported managed installations.
- Choose stable or test releases for LarpCity.
- Save a working combination of LarpCity graphics components and restore it later.
- Export diagnostics to help investigate problems.

The launcher uses graphics components within the ports' environment without replacing your system Mesa driver.

**More consistent frames in LarpCity:** in the developer's tests on Fedora KDE 45 with an AMD GPU, reusing Xmem's graphics layer through Fusion improved frame consistency. To the developer, the gameplay feel recalls the PS3 experience. Results may vary with hardware, scene, and settings.

## Compatibility and observed usage

Sen614 targets **Fedora Linux x86_64 with an AMD GPU**. You must supply your own legally obtained local copy of the game.

These values were observed in the developer's test:

| Item | Test result |
| --- | --- |
| **System** | Fedora KDE 45 |
| **GPU** | AMD |
| **Graphics settings** | Series X preset, high quality |
| **Reported memory (Commit)** | Approximately **6.9 GB** |
| **VRAM** | Approximately **10.6 GB** |

These values show usage at that moment, not minimum requirements. Usage can vary with the scene and settings. Commit is the overlay reading; also allow RAM for the operating system and other applications.

## Download and first steps

**v0.5.0 is available as source code; the Fusion AppImage is not yet included.** Earlier AppImages do not contain this version's new features. See the [release notes](docs/releases/0.5.0.md).

For a version available as an AppImage, download the file from [Releases](https://github.com/SeNeTiCo/launcher-Sen614/releases), make it executable, and open it:

```bash
chmod +x ./Sen614-*.AppImage
./Sen614-*.AppImage
```

Run without `sudo`.

1. Choose **Xmem** or **LarpCity** in the launcher.
2. Install through the app or use **Configure this port** to select an existing installation.
3. Select the game folder and, optionally, an existing save folder.
4. Authorize installation of required packages when prompted.
5. Launch the port and adjust graphics through its menu.

**LarpCity requires a prepared, compatible Xmem base first.** The launcher does not yet install this base independently for LarpCity.

## Before you start

- Manual LarpCity installations are updated outside the launcher. LarpCity uninstall and reinstall actions are not yet available.
- Managed LarpCity updates keep the previous version and a recovery copy of saves when present. Returning to the previous version does not automatically restore saves.
- Controller compatibility depends on the port and its components.
- Computers with multiple GPUs may need additional adjustments.
- Testing used an existing Fedora setup; installation of this version on a clean system has not yet been validated.

## Need help?

Export diagnostics through the launcher and review the file before sharing it. If information is missing, check the original local log. Do not publish saves or raw logs containing personal data.

<details>
<summary>Technical details and building from source</summary>

- The launcher accepts Fedora `x86_64` and checks for an AMD GPU.
- The CPU must support `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `movbe`, `xsave`, `sse4_2`, `ssse3`, `popcnt`, and `cx16`.
- The warning below **24 GiB of RAM** compares against the reference machine and does not block execution.
- An active user `systemd` session is required. Missing packages are installed through Polkit with authorization.
- LarpCity uses X11 or XWayland with valid `DISPLAY` and `XAUTHORITY`. The current script uses `/dev/dri/renderD128`.
- Manual LarpCity installations require the Linux FULL package, including `bin/larp.exe` and `bin/fsr`.
- The managed environment uses private GE-Proton and Mesa RADV. Previous selections or a combination marked as working can be restored.
- Some Xmem base components reference revision `6d35379e9622b490ffcd1ff6b77da212c4554aa5`; an arbitrary revision does not guarantee a compatible base.
- Managed data is stored in `~/.local/share/victory-xmem-launcher`, or `$XDG_DATA_HOME/victory-xmem-launcher`. Manually selected folders stay in their chosen locations.
- Optional integrations: `ffplay` for music, MangoHud on supported launch paths, and `wl-copy` on Wayland.

To build, use Rust **1.100.1** as specified in `rust-toolchain.toml`:

```bash
cargo build --release --locked
```

Building does not install the components required to run the ports. The code uses Rust with Iced.

</details>

## Support development

Enjoying Sen614? You can support the project on [Ko-fi](https://ko-fi.com/senetico). Every contribution is voluntary.

## Notices and license

Sen614 is independent and is not affiliated with hardware vendors, publishers, or port maintainers. It does not encourage piracy or include or download games, keys, or firmware. Original game files are accessed read-only during execution.

Ports and updates run external code with user permissions. The launcher does not provide complete user-account isolation. See the [Terms of Use](TERMS_OF_USE.md), [Disclaimer](DISCLAIMER.md), and [security review](docs/SECURITY-REVIEW.md).

Original code is licensed under the [Apache License 2.0](LICENSE). Third-party components retain their own licenses: [NOTICE](NOTICE) and [third-party licenses](THIRD_PARTY_LICENSES.txt).
