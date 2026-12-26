# Compilação e testes — Sen614 0.9.0

Documento técnico para desenvolvimento e testes. O README principal é voltado
ao usuário final.

## Nomenclatura interna vs. Release

Os identificadores internos (nomes de crates, binários, App ID Flatpak e pastas
de dados) permanecem estáveis entre versões para preservar atualizações,
atalhos `.desktop`, configurações e saves dos usuários. Apenas os nomes de
exibição mudam conforme o codinome da release (definidos em
`crates/sen614-ui-kit/src/lib.rs`).

| Nome na Release / UI | Nome interno no código | Motivo |
| --- | --- | --- |
| **Sen614 0.9.0 "Hermes"** | Crate/binário `victory-xmem-launcher` (`apps/hermes`) | Nome técnico herdado da v1; mantido no binário e no Flatpak (`command: victory-xmem-launcher`) para não quebrar upgrades e atalhos existentes. |
| **Sen614 0.9.0 "Super Saiyajin 2"** | Crate/binário `sen614-fusion` (`apps/fusion`) | `fusion` é o nome técnico estável do app secundário; `"Super Saiyajin 2"` é o codinome temático da release `0.9.0`. |
| **Sen614** (`Sen614.flatpak`) | App ID `io.github.senetico.Sen614`, dados em `~/.local/share/sen614` e `~/.local/share/sen614-fusion` | Identificadores fixos entre releases para manter compatibilidade de dados e atualizações automáticas. |

## Mapa do repositório

| Caminho | Responsabilidade |
| --- | --- |
| `apps/hermes/` | App principal (**Hermes**): instalador de dependências, atualizador do launcher e port **PengVIn**. |
| `apps/fusion/` | App secundário (**Super Saiyajin 2 / Fusion**): execução e atualização do **`larp-more-better`**, logs e diagnósticos. *(Os módulos `ports/xmem` e `ports/larp_xmem` são legado mantido temporariamente pelos utilitários compartilhados de runtime, jogo e saves.)* |
| `crates/sen614-core/` | Serviços compartilhados: comandos no host (`flatpak-spawn`), downloads verificados, pacotes, logs seguros, storage e updater. |
| `crates/sen614-manager/` | Gerenciador de itens instalados e lixeira (Hermes e Fusion). |
| `crates/sen614-ui-kit/` | Tema visual, ícones, música, integração `.desktop`, entrada de controle e nomes de exibição da release. |
| `flatpak/` | Manifesto, arquivos `.desktop` e metadados AppStream do bundle `Sen614.flatpak`. |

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
