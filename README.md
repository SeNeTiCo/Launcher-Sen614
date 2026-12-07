# Sen614

**English** | [Português (Brasil)](README.pt-BR.md)

An independent, open-source graphical launcher written in Rust (Iced), created exclusively to simplify Linux environment preparation, configuration, and execution of the **VIctory-xmem** port on Fedora Linux with an AMD GPU.

## Video demonstration

See how Sen614 works in this demonstration video:

[![Watch the Sen614 demonstration on YouTube](https://img.youtube.com/vi/xguVZ6WAhfA/hqdefault.jpg)](https://youtu.be/xguVZ6WAhfA)

**[▶ Watch the demonstration on YouTube](https://youtu.be/xguVZ6WAhfA)**

> **Important notice — Anti-piracy policy and legal compliance**
>
> * **Sen614 does not encourage, facilitate, tolerate, or have any connection with piracy**.
> * The application **does not download, host, distribute, index, or include game files, ROMs, game ISOs, game cryptographic keys, or console firmware**. The installer's technical downloads consist of the port, its runtimes, tools, SDKs, and dependencies, subject to their respective licenses and terms of use.
> * The **launcher's own code does not implement game key acquisition, game decryption, or DRM circumvention**. This description applies to Sen614; the port and runtimes are external projects and must be considered separately.
> * Sen614 operates strictly as an independent technical tool to prepare the environment and simplify running the **VIctory-xmem** port, requiring users to supply their own local files **obtained entirely legally**.
> * **For now, VIctory-xmem (Xmem) is the only port integrated into and supported by the application.**

## Support the project

Is Sen614 useful to you? You can leave a coffee on Ko-fi as a thank-you for the work behind the app. Donations are entirely optional.

**[☕ Support Sen614 on Ko-fi](https://ko-fi.com/senetico)**

---

## Support status and test environment

* **Currently a single port:** Although the interface includes profiles and port selection, **only VIctory-xmem** is currently implemented.
* **Tested environment:** The application **has only been tested on Fedora KDE 45 (x86-64)** with an AMD GPU.
* **Actual test environment conditions:** The test machine already had **OBS Studio** and **ChatGPT** installed before the launcher was run. Because shared packages and libraries may already have been present, the exact number of packages downloaded may differ on a clean Fedora installation.
* **System restrictions:** The initial inspection rejects other Linux distributions, architectures other than `x86_64`, and systems without a detected AMD GPU. Other Fedora versions trigger a warning and have not been tested.
* **Compatibility limits:** Operation depends on the hardware and runtime; compatibility with every AMD GPU or every graphics feature (such as ML frame generation) is not guaranteed.

---

## What Sen614 does (and does not do)

### What it does

* **Bilingual interface:** Portuguese and English.
* **System inspection:** Checks for Fedora x86-64, an AMD GPU, CPU instructions, total RAM, and required tools.
* **Basic technical validation of the local folder:** Checks whether the user-provided directory contains the minimum structure, executable, and manifest expected by the port before starting (it does not fully verify or modify game files).
* **VIctory-xmem (Xmem) environment installation:** Downloads the port's public source code, builds and installs the `victory.exe` executable, installs missing Fedora packages (with user authorization), downloads the runtime and external third-party dependencies (subject to their respective licenses), and prepares a private environment in its own directory.
* **Shader preparation and execution:** Runs `VIctory-xmem`'s `shaders`, `warm`, and `play` modes with activity monitoring and an option to end the session.
* **Settings and profiles:** Provides presets (Minimum, Medium, and High), validated manual settings, local profiles, and selection of an existing save folder.
* **Maintenance:** Updates the port, restores the previous version, rebuilds only the executable, and uninstalls the port executable.
* **Diagnostics:** Keeps local logs and exports a filtered TXT file for sharing.

### What it does NOT do

* **It does not download, host, or distribute game files, ROMs, game ISOs, game cryptographic keys, or console firmware.**
* **It does not encourage piracy** or provide links, instructions, or support for obtaining games or third-party content without authorization.
* **Its own code does not implement game key acquisition, game decryption, or DRM circumvention.** This statement describes the launcher; it is not an audit of every external component it runs.
* **It does not replace the system Mesa driver** (it builds and uses a private Vulkan driver only during the port session).
* **It does not install a full Windows system** (it creates only a private Wine prefix configured for the port).
* **It does not unlock encrypted drives** or collect passwords for external volumes.
* **It does not run other ports** besides VIctory-xmem in this version.

---

## Requirements checked by the code

| Item | Checked requirement |
| --- | --- |
| **Operating system** | Fedora Linux `x86_64` (tested only on **Fedora KDE 45**). |
| **GPU** | AMD display device detected on the PCI bus (`0x1002`). |
| **CPU** | Instructions: `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `movbe`, `xsave`, `sse4_2`, `ssse3`, `popcnt`, `cx16`. |
| **Session and permissions** | Regular user with an active user `systemd` instance. Authentication through **Polkit** (`pkexec`) only to install missing Fedora packages. |
| **RAM** | Warns below `24,576 MiB` (neither a hard block nor a performance guarantee). |
| **Network** | Required to download packages, runtime, SDKs, source code, and crates that are not already cached. |
| **Storage** | Space beyond the game files for runtime, SDKs, toolchains, builds, and caches. |
| **Game files** | **Supplied exclusively by the user from a legally obtained copy.** The launcher only validates the local folder and does not download or distribute games. |

---

## Download and use

Download the Linux x86-64 application **`Sen614-0.1.0-x86_64.AppImage`** from the **[Sen614 Releases page](https://github.com/SeNeTiCo/launcher-Sen614/releases)**. **You do not need to download the source code or build the launcher.**

1. On Fedora 45 KDE, enable execution permission in the file properties and open it with a double-click as a **regular user** (do not use `sudo`). Alternatively, run these commands in a terminal in the file's directory:
   ```bash
   chmod +x ./Sen614-0.1.0-x86_64.AppImage
   ./Sen614-0.1.0-x86_64.AppImage
   ```
2. Choose the language and select **your local folder containing the files from your legally obtained copy**.
   * If the folder is on an external SSD or a password-protected volume, mount and unlock the drive in your file manager before selecting it.
3. Start installation and authorize the installation of missing Fedora packages through Polkit.
4. Wait for the technical environment components to download, the port to build, and final validation to complete.
5. Choose your preferred preset/settings, click **Prepare shaders**, and then **Play**.

---

## What is downloaded and installed (full transparency)

Sen614 prepares a private environment (at `~/.local/share/victory-xmem-launcher` or `$XDG_DATA_HOME/victory-xmem-launcher`) to build and run **VIctory-xmem**. **No game files or copyrighted game content are downloaded at any stage.**

### 1. System packages (Fedora / DNF5)

* The installer has an **approved list of 226 Fedora package names** (214 in the base profile + 12 additions).
* It checks which packages are already installed and asks `dnf5` (with `install_weak_deps=True`) to install **only the missing ones** and their dependencies.
* The actual download count varies with the packages already on the computer (in the Fedora KDE 45 test environment with OBS and ChatGPT installed, the transaction recorded **207 RPMs** installed, with approximately **867 MiB downloaded** and **3 GiB of additional disk space used at this stage**). These figures cover only the RPMs in that transaction; they exclude downloads and storage for GE-Proton, toolchains, SDKs, and other external components.

### 2. External components downloaded by the initial installer

The versions below correspond to the initial installer (VIctory-xmem commit `b581f7e0a8086158953a64068ba29305d5450d68`). Future port updates may change scripts and dependencies.

| Component | Initial version / reference | Purpose |
| --- | --- | --- |
| **VIctory-xmem** | Commit `b581f7e0a8086158953a64068ba29305d5450d68` | Port source code and scripts. |
| **GE-Proton** | `GE-Proton11-16-x86_64` | Private Wine runtime used to run the port. |
| **Rust / Rustup** | Toolchains `1.98.1` and `1.100.1` + target `x86_64-pc-windows-msvc` | Builds the port in a dedicated environment (`toolchains/`). |
| **Port Rust crates** | As specified in VIctory-xmem's `Cargo.lock` | Rust libraries required to build `victory.exe`. |
| **xwin** | `0.10.0` (removed after use) | Temporary utility for obtaining MSVC/Windows SDK headers and libraries. |
| **MSVC and Windows SDK** | Resolved by `xwin` (no version pinned in the command) | Port cross-compilation in `deps/msvc`. |
| **Mesa RADV** | `mesa-26.3.1` + port patches | Built as a private AMD Vulkan driver (`deps/mesa-inst`). |
| **vkd3d-proton** | Commit `71cae091b06571e51446cf2a937f0b04c237c04d` + patches and submodules | D3D12-to-Vulkan translation (`d3d12.dll`, `d3d12core.dll`). |
| **DXC** | `v1.9.2609` (`dxc_2026_09_29.zip`) | Extracts `dxcompiler.dll` and `dxil.dll`. |
| **DXVK** | `3.1.1` | Extracts only `dxgi.dll` (x64). |
| **D3DCompiler 47** | Pinned object from the `fxc2` project | Shader compilation (`d3dcompiler_47.dll`). |
| **FidelityFX SDK** | `v2.4.0` | Upscaling and frame generation DLLs (`deps/fsr4`). |
| **AMD FFX Driver** | `amdxcffx64_v4.1.1_398EA93C15D554EFB7ECE1F4CD057554.xz` | AMD component (`amdxcffx64.dll`) for FidelityFX. |
| **Local Python environment** | `meson`, `mako`, `pyyaml`, `packaging` (+ transitive dependencies such as `MarkupSafe`) | Virtual environment (`deps/venv`) for configuring and generating builds. |

* **Integrity verification:** The launcher verifies GE-Proton with SHA-512; the initial setup scripts verify `xwin`, DXC, DXVK, D3DCompiler 47, FidelityFX, and AMD FFX with SHA-256. Python packages and SDKs obtained through `xwin` do not have versions pinned in the initial command.
* **Build and prefix:** Setup builds Mesa, vkd3d-proton, and `victory.exe`, creates the private Wine prefix, and configures it as Windows 11 (`winecfg -v win11`).

### 3. Observed counts and measurement limits

To avoid imprecise figures, the table below summarizes what was actually observed during the technical assessments:

| Measurement | Observed value | Actual meaning |
| --- | ---: | --- |
| Approved Fedora package list in the code | 226 | Names checked by the installer; **not** a fixed download total. |
| RPM transaction recorded on the test machine | 207 | Packages installed by DNF on Fedora KDE 45 (with OBS and ChatGPT already installed). |
| Historical reconstruction without 7 pre-existing packages | 214 | Historical estimate for the same repository state; **not** a clean-install test. |
| Expanded RPM inventory in the local environment | 829 | Includes libraries already on the system and optional dependency chains; **does not** mean 829 downloads. |
| Port crates downloaded in the observed log | 82 | Unique downloads recorded in `installation.log` (out of 100 entries in the port's lockfile). |
| Downloaded `rustup` components | 13 | Recorded during preparation of the two Rust toolchains. |

> **Transparency note:** The exact total of all artifacts downloaded on a completely clean Fedora KDE 45 installation has not yet been measured in an isolated environment (VM/container).

---

## Optional features and integrations

Music, the overlay, and clipboard integration use optional tools that the installer's package list does not explicitly request. Dialog and link-opening tools are on that list and are installed when missing:

* **Menu music:** Already included in the application; played through `/usr/bin/ffplay` when available. The installer does not explicitly request the package that provides `ffplay`.
* **FPS overlay:** Detects an existing **MangoHud** installation (the launcher does not install MangoHud or change its settings).
* **Clipboard (Wayland):** Uses `/usr/bin/wl-copy` when exporting diagnostics. The installer does not explicitly request the `wl-clipboard` package.
* **Dialogs and links:** Uses `kdialog` and `xdg-open`. The `kdialog` and `xdg-utils` packages are on the approved list and are installed when missing.

---

## Settings, updates, and uninstallation

* **Initial configuration:** **Minimum** preset, `series-x` profile, `1920x1080` output, and ML frame generation (adjustable by the user). The `series-s` profile disables frame generation and FSR 4, limiting output to `1920x1080`.
* **Check and update:** Runs the port's `update.sh` (`origin/main`, `release` build of `victory`) while preserving the previous state.
* **Restore previous version:** Reverts the port's code/executable to the previously saved state.
* **Reinstall:** Rebuilds only `victory.exe` using offline Cargo and existing dependencies, keeping a backup in case of failure.
* **Uninstall:** Removes **only the port executable**. Fedora packages, dependencies, the prefix, saves, caches, and settings are preserved (it does not run `dnf remove`).

---

## Storage, logs, and privacy

Managed data is stored in `~/.local/share/victory-xmem-launcher` (or `$XDG_DATA_HOME/victory-xmem-launcher`), organized into `config.toml`, `profiles.toml`, `installation.toml`, `runtimes/`, `toolchains/`, `versions/`, `data/`, `logs/`, and `downloads/`.

* **Logs:** Full session output is saved locally and archived in `.xz` format.
* **Export diagnostics:** Creates a separate `.txt` file, filtering personal paths and identified sensitive data. Because `config.toml` and raw logs contain local paths, always use the export feature and review the file before sharing it.

---

## Build the launcher from source

The launcher uses Rust edition 2024 (`rust-toolchain.toml` specifies `1.100.1`). In the directory containing `Cargo.toml`:

```bash
cargo build --release --locked
```

*Note: Running the prebuilt binary does not download the 257 crates in the Linux dependency graph used to build the launcher itself.*

---

## Legal compliance, copyright, and user responsibility

Sen614 was designed to operate in compliance with copyright and intellectual property laws:

1. **Strictly technical nature and third-party materials:** Sen614 is a graphical interface that orchestrates a build and execution environment on Linux. The launcher package does not include the game files required to run the game. It uses third-party libraries, fonts, music, presets, and visual assets, which retain their respective licenses and notices. See `THIRD_PARTY_LICENSES.txt`. Authorization to redistribute the images in `assets/images` is not yet documented in the project's notices.
2. **Piracy prohibition and moderation policy:** This project **does not encourage, support, or facilitate piracy**. Requests, links, instructions, or discussions about obtaining, downloading, or extracting game files without authorization are not allowed in *Issues*, *Pull Requests*, or project-related channels. Maintainers are responsible for moderation: they review content and may remove it, close discussions, and block participants who violate this policy. This is a participation rule for project channels, not an automatic mechanism in the application.
3. **Launcher's scope regarding DRM:** Sen614's own code does not implement game key acquisition, game decryption, or DRM circumvention. The launcher prepares and starts external programs; this statement describes its own functions and does not certify the behavior of every version of the port or external runtimes.
4. **Sole user responsibility:** Users are solely responsible for ensuring that they have the legal right to use the local files they select in the application, and for complying with applicable laws in their jurisdiction and third-party license terms.
5. **Independence and lack of affiliation:** Sen614 is an independent project, with no affiliation, sponsorship, or endorsement from hardware manufacturers, game developers/publishers, or maintainers of the external projects listed below. All trademarks mentioned belong to their respective owners.

For the full terms of use and disclaimer, see `TERMS_OF_USE.md` and `DISCLAIMER.md`.

---

## License and credits

* **Sen614 license:** **Apache License 2.0 (`Apache-2.0`)**. See `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.txt`, `TERMS_OF_USE.md`, and `DISCLAIMER.md`.
* **Included music:** *Synth Wave by Alex*, by Alex McCulloch (Pro Sensory) — **CC0 1.0 Universal (`CC0-1.0`)** license ([OpenGameArt](https://opengameart.org/content/synth-wave-by-alex)).
* **Launcher libraries:** Iced (graphical interface), Serde, TOML, thiserror, quick-xml, regex, and rustix. Their licenses and notices are in `THIRD_PARTY_LICENSES.txt`.
* **Font:** Fira Sans — SIL Open Font License 1.1; see the notices in `THIRD_PARTY_LICENSES.txt`.
* **Presets and option descriptions:** The catalog in `config/xmem` uses presets and descriptions from VIctory-xmem, commit `b581f7e0a8086158953a64068ba29305d5450d68`, under `GPL-3.0-or-later`. This credit refers to configuration data and descriptions used in the launcher; the VIctory-xmem program runs externally. See `config/xmem/README.md` and `THIRD_PARTY_LICENSES.txt`.
* **External projects used by the port environment:** [VIctory-xmem](https://github.com/lobomfz/VIctory-xmem), [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom), [Mesa](https://gitlab.freedesktop.org/mesa/mesa), [vkd3d-proton](https://github.com/HansKristian-Work/vkd3d-proton), [xwin](https://github.com/Jake-Shadle/xwin), [DirectXShaderCompiler](https://github.com/microsoft/DirectXShaderCompiler), [DXVK](https://github.com/doitsujin/dxvk), and [FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK). Each project maintains its own license.
