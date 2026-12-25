# Compilação e testes — Sen614 0.9.0

Documento técnico para desenvolvimento e testes. O README principal é voltado
ao usuário final.

## Ambiente testado

- Fedora KDE 45 `x86_64`, GPU AMD/RADV.
- Flatpak 1.18+.
- Rust especificado em `rust-toolchain.toml` (ou Rust stable compatível do SDK
  Flatpak).

## Build nativo

```bash
cargo build --workspace --release --locked
```

Gera:

- `target/release/victory-xmem-launcher` — Hermes
- `target/release/sen614-fusion` — Super Saiyajin 2

Verificações:

```bash
cargo test --workspace --locked
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo fmt --all -- --check
```

Build com devtools (somente Hermes, pasta separada e ignorada no repositório):

```bash
CARGO_TARGET_DIR=target/devtools-build \
  cargo build --release --locked --features devtools
```

## Build Flatpak local

Instale as ferramentas e runtimes:

```bash
sudo dnf install flatpak flatpak-builder appstream-compose
flatpak remote-add --user --if-not-exists flathub \
  https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y flathub \
  org.freedesktop.Platform//25.08 \
  org.freedesktop.Sdk//25.08 \
  org.freedesktop.Sdk.Extension.rust-stable//25.08
```

No diretório do projeto:

```bash
flatpak-builder --user --force-clean --default-branch=stable \
  --repo=repo flatpak/build flatpak/io.github.senetico.Sen614.yml
flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo \
  repo Sen614.flatpak io.github.senetico.Sen614 stable
```

Instalação local do bundle:

```bash
flatpak install --user --reinstall ./Sen614.flatpak
flatpak run io.github.senetico.Sen614
flatpak run --command=sen614-fusion io.github.senetico.Sen614
```

## Instalação alternativa pelo terminal

Se o Discover não abrir o bundle:

```bash
flatpak remote-add --user --if-not-exists flathub \
  https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./Sen614.flatpak
```

## Diagnóstico e logs

- Hermes: `~/.local/share/sen614/logs/` (`install.log`, `update.log`); CLI
  `--diagnose`.
- Super Saiyajin 2: `~/.local/share/sen614-fusion/logs/` (`xmem`, `larp_xmem`,
  `larp_more_better`); CLI `--preflight`, `--lmb-status`, `--lmb-dry-run`.
- Dados do Hermes: `~/.local/share/sen614`.
- Dados do Super Saiyajin 2: `~/.local/share/sen614-fusion`.
- Instalações legadas do Xmem em `~/.local/share/victory-xmem-launcher` são
  adotadas quando presentes.

## Release

O workflow `.github/workflows/release.yml` é disparado por tags `v*`:

1. compila o workspace dentro do SDK Flatpak;
2. gera `Sen614.flatpak` com `runtime-repo` do Flathub;
3. instala o bundle e roda smoke tests de `--version` do Hermes e do Fusion;
4. gera `SHA256SUMS.txt` e `latest.json`;
5. publica o GitHub Release.

Não faça push de tag/release sem autorização explícita.
