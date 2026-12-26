# Sen614 0.9.0 "Hermes" / Super Saiyajin 2

**English** | [Português (Brasil)](README.pt-BR.md)

> [!IMPORTANT]
> **Notice on Fedora support:** Official support for **Fedora** is being discontinued. Because Fedora diverges from the conventions of most mainstream Linux distributions and enforces strict system-specific requirements, developing, packaging, and maintaining compatibility for it has become disproportionately complex.
>
> Future releases—if any are published—will focus on **Linux Mint** and **Debian-based (`.deb`) distributions**. Please note that a Linux Mint / Debian update is not guaranteed, though it remains a possibility.

A launcher to install, update, and play game ports on Linux with an English or Portuguese interface. It brings together **Hermes** (main app and PengVIn installer) and **Super Saiyajin 2 (Fusion)** (to play `larp-more-better`).

[Downloads](https://github.com/SeNeTiCo/launcher-Sen614/releases) · [Support on Ko-fi](https://ko-fi.com/senetico) · [Release notes](docs/releases/0.9.0.md)

> **Legal notice:** Sen614 does not encourage, support, or facilitate piracy.
> To use this launcher, you must own a **legitimate copy/license of the game**
> — the app itself asks you to confirm this before validating the game folder.
> Sen614 does not download, host, distribute, or include game files,
> cryptographic keys, or console firmware.

## Demo

[![▶ Watch Sen614 in action](https://img.youtube.com/vi/exh24Iy06N4/maxresdefault.jpg)](https://youtu.be/exh24Iy06N4)

> [!NOTE]
> - **About the video:** This recording shows an earlier version (**0.5.0**). Version **0.9.0** was tested locally before release, but an unrelated OS issue during shutdown corrupted the Fedora test environment before a new video could be recorded.
> - **Source availability:** Because Sen614 is an independent, non-commercial project, it does not mirror or host third-party ports. Installations and updates depend directly on upstream availability: **`larp-more-better`** may stop working for future downloads/updates if its upstream source goes offline, whereas **PengVIn** is likely to remain available longer thanks to the decentralized **Radicle** network and verified **HTTPS** fallback seeds.

## What you can do

- Install dependencies and **PengVIn** through **Hermes**.
- Install, update, and roll back **`larp-more-better`** through **Super Saiyajin 2**.
- Switch between **English** and **Portuguese** in both apps.
- Choose your save folder, console profile (**Series X** or **Series S**), and skip-intro option.
- Use an existing manual `larp-more-better` installation with automatic validation.

## Requirements

- **`x86_64` Linux** with **Flatpak** installed (tested on **Fedora KDE 45**; dependency installation was implemented for **Debian/Ubuntu**, **Arch**, and **openSUSE** as well, but full compatibility on those distributions cannot be guaranteed without direct testing).
- **AMD GPU** (experimental **NVIDIA** support for `larp-more-better`).
- Internet access to download dependencies and updates.
- A legally obtained copy of the game supplied by you.

## Download and install

1. On the [Releases](https://github.com/SeNeTiCo/launcher-Sen614/releases) page, download **`Sen614.flatpak`**.
2. **Double-click** the downloaded file to open it in **Discover** (if it does not open, use **Open With → Discover**).
3. Click **Install**. If prompted to install the runtime or enable Flathub, accept.
4. Launch **Hermes** or **Super Saiyajin 2** from your applications menu.

## First steps

1. Open **Hermes** if you want to install **PengVIn** (or open **Super Saiyajin 2** directly).
2. In **Super Saiyajin 2**, install **`larp-more-better`** through the launcher (or select an existing installation).
3. Select the folder containing your lawful game backup and **confirm that you own a legitimate license/copy**.
4. Optionally select your save folder and console profile (**Series X** or **Series S**).
5. Click **Play**.

## Good to know

- Graphics settings are adjusted inside each port's own menu.
- You can check for `larp-more-better` updates from the main screen and roll back to the previous version if needed.
- External or encrypted drives must be mounted and unlocked before selecting the game folder.
- Controller navigation in the launcher only works while the window is focused.
- The game itself is not included in the download.

## Support development

Enjoying Sen614? You can support the project on [Ko-fi](https://ko-fi.com/senetico). Every contribution is voluntary.

## Notices and license

Sen614 is an independent project and is not affiliated with hardware vendors, game publishers, or port maintainers.

Sen614's own code does not obtain keys, decrypt games, or bypass DRM. Original game files are accessed read-only during execution.

Ports and updates run external code with your user permissions; the launcher does not provide full account isolation.

See the [Terms of Use](TERMS_OF_USE.md), [Disclaimer](DISCLAIMER.md), and [Security Review](docs/SECURITY-REVIEW.md).

Sen614's original code is licensed under the [Apache License 2.0](LICENSE). Third-party components retain their own licenses — see [NOTICE](NOTICE) and [third-party licenses](THIRD_PARTY_LICENSES.txt).

Building and technical details: [docs/BUILDING.md](docs/BUILDING.md)
