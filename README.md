# Sen614 0.9.0 "Hermes" / Super Saiyajin 2

**English** | [Português (Brasil)](README.pt-BR.md)

Sen614 is a launcher for running game ports on Fedora Linux with an AMD GPU.
It brings together **Hermes**, the main application, and **Super Saiyajin 2**,
which runs legacy and adapted ports.

> **Legal notice:** Sen614 does not encourage, support, or facilitate
> piracy. To use the application and run any port, you must have obtained
> a legal copy of the game and have the right to use it on this computer.
> Sen614 does not download, host, distribute, or include game files,
> game keys, or console firmware.

## What is in this version

- Hermes to install dependencies and PengVIn.
- Super Saiyajin 2 with three ports: **Xmem**, **larp-xmem** and **larp-more-better**.
- Portuguese and English interface in Super Saiyajin 2 as well.
- Legal copy confirmation when validating the game folder.
- Save folder selection and console profile (Series X or Series S).
- Validated manual installation and restoring the previous version of larp-more-better v0.8.1.

## Requirements

- Fedora Linux `x86_64` with an AMD GPU.
- Flatpak installed.
- Internet access to download the runtime and dependencies when needed.
- A legal copy of the game supplied by you.

Other distributions have not yet been validated for running the game.

## Download and open

1. On the Releases page, download **`Sen614.flatpak`**.
2. **Double-click** the downloaded file. Discover will open the installation screen.
3. Click **Install**. If it asks to install the runtime or enable Flathub, accept.
4. Open **Hermes** or **Super Saiyajin 2** from the applications menu.

If the file does not open in Discover, use **Open With → Discover**. The
terminal alternative is documented in [docs/BUILDING.md](docs/BUILDING.md).

## First steps

1. Open **Hermes** and install PengVIn if you want to use it.
2. Open **Super Saiyajin 2** from the applications menu.
3. Install or adopt **Xmem** first. The current ports in Super Saiyajin 2 use
   the Xmem base.
4. In **Settings**, select the game folder and confirm that you have a legal
   copy of the game.
5. Choose the port: **Xmem**, **larp-xmem** or **larp-more-better**.
6. Optionally configure the save folder and console profile.
7. Click **Play**.

## Good to know

- **Xmem** and **larp-xmem** are marked as **Abandoned** and no longer receive
  updates.
- **larp-more-better** uses the fixed **v0.8.1** version. There is no automatic
  online update yet; you can restore the previous version when available.
- Each port keeps saves separate by default. Existing saves can be selected
  manually; there is no automatic migration.
- Graphics adjustments are handled by each port's own menu.
- External or encrypted drives must be mounted and unlocked.
- Controller input only works while the launcher window is focused.
- The game itself is not included in the download.

## Need help?

- In Super Saiyajin 2, use **Show log** to view status and errors.
- In Hermes, use **Copy log** to copy the log to the clipboard.
- Logs are stored in `~/.local/share/sen614/logs/` and
  `~/.local/share/sen614-fusion/logs/`.
- Do not share saves or logs that may contain personal data.

## Notices and license

Sen614 is an independent project and is not affiliated with hardware vendors,
game publishers, or port maintainers.

Ports and updates run external code with the user's permissions. The launcher
does not provide complete account isolation.

See the [Terms of Use](TERMS_OF_USE.md), [Disclaimer](DISCLAIMER.md), and
[Security Review](docs/SECURITY-REVIEW.md).

Sen614's original code is licensed under the [Apache License 2.0](LICENSE).
Third-party components retain their own licenses. See [NOTICE](NOTICE) and the
[third-party licenses](THIRD_PARTY_LICENSES.txt).

Development and building: [docs/BUILDING.md](docs/BUILDING.md)
