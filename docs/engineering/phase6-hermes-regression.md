# Fase 6 — Relatório de regressão do Hermes

Data: 2026-12-24

## Verificações automatizadas

- `cargo test --workspace --locked`: **91 passed, 0 failed, 1 ignored**
  (teste de rede).
- `cargo clippy --workspace --locked --all-targets -- -D warnings`: limpo.
- `cargo fmt --all -- --check`: limpo.
- `cargo build --workspace --release --locked`: sucesso.
- `CARGO_TARGET_DIR=target/devtools-build cargo build --release --locked --features devtools`: sucesso.
- `victory-xmem-launcher --version`: `Sen614 0.5.0`.
- `victory-xmem-launcher --diagnose`: `fedora 45 (x86_64) | RAM: 31999 MiB | GPU AMD: true`; `Pacotes ausentes para PengVIn: nenhum`.

## Fronteiras preservadas

- Hermes continua sem depender de `sen614-fusion`; teste de arquitetura
  passando.
- `cargo tree -p victory-xmem-launcher` não inclui o crate do Fusion.
- UI, fluxo de dependências e abertura do PengVIn não foram alterados nesta
  fase.
- Manifest Flatpak permanece sem o binário do Fusion (entra na Fase 7).

## Hashes dos binários

- Hermes release:
  `09875f215a41e78b99357b2a18c2550166fd83d8a3c0efe3480fbcb287eb1f33`
- Fusion release:
  `d28f216da6ceaca9bff221a98902285e1c68f6cb016cfcf1320e56706a344a9c`
- Hermes devtools local:
  `bc1bbd715fd03645c70685ae613f07193ed8b50bd60661568945f5c1a7f33f63`

## Instalação v1 preservada

Hashes conferidos após os dry-runs:

- `config.toml` v1: `017db7d3a13b18b0223a55a414cec92054780a07a1bb1aaf30efe553ef70fd07`
- `version-state.toml` v1: `c5c426b5b51cc6d758d885ee1ef2fd87c0402ac29ddb7d05899948b0d1285255`
- `Larp/bin/larp.exe` v1: `3e8358c7160e8b40ca5086005ff1aa78611019a81aaf75048d2b7f04107fe45f`

## Pendências manuais

- Execução real do jogo pelo Fusion (Xmem e larp-xmem) e coleta do benchmark
  da Fase 6.
