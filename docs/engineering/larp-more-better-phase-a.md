# larp-more-better no Fusion — Fase A: auditoria e contrato

Data: 2026-12-24

## Escopo

Fase A do plano de integração do `larp-more-better` no Fusion:
auditoria do pacote oficial v0.8.1 e congelamento do contrato de execução, sem
alterar Xmem, larp-xmem, UI ou instalação.

## Pacote oficial auditado

- Repositório: `larp-more-better/larp-more-better`
- Tag: `v0.8.1`
- Asset: `LarpMoreBetter-0.8.1.zip`
- Tamanho: `227701264` bytes
- SHA-256:
  `4366518eda1362ad040477a591da75699098dbb70355e000490974cc29d7c724`
- Raiz única dentro do ZIP: `LarpMoreBetter-0.8.1/`
- 38 arquivos, `401660591` bytes descompactados
- `bin/BUILD.txt`:
  - `version=0.8.1`
  - `engine_commit=ec5b73abe2899ad708eef8b95baaf36c93896a8f`
  - `launcher_commit=258ed190c4ee86d00766a24101be700ad8bcd346`
  - `config_schema=1`
  - `cpu_variants=x86-64-v3,znver5`
- Hashes fixados:
  - `larp-launcher.exe`:
    `1ec50381afcfe71178a49cf4d50ea440fb8c2d2cc5729ed33f763c30f5afd866`
  - `bin/larp.exe`:
    `b5c223483973cadf346830588501bda7d236e008aa8fbc70b55db7ea39efda3d`
  - `bin/larp-znver5.exe`:
    `cde07a26fa27976267251d26699509898adb6dcdcd6ea228aff314637f8909b7`

## Contrato verificado

Testes descartáveis com o `bin/larp.exe` oficial sob Wine:

- `larp.exe --help` e `larp.exe run --help` confirmam o CLI do motor:
  `run <exe> --execute --console series-x|series-s --config <path> --progress-file <path> --`
- `larp.exe cpu-variant` retorna `znver5`, `alderlake` ou `x86-64-v3`; como o
  ZIP v0.8.1 só traz `larp.exe` e `larp-znver5.exe`, apenas `znver5` seleciona
  o binário Zen 5 e o restante cai em `bin/larp.exe`.
- `larp.exe config` usa `LARP_CACHE_DIR` e `LARP_DATA_DIR`; `lmb.toml` ausente
  é tratado pelo próprio motor com os defaults (`LmbDocument::new()`), e o F10
  escreve no caminho ativo passado por `--config`.
- O motor lê `lmb.toml` via `--config`; o Fusion não precisa (e não deve)
  reimplementar heurísticas do launcher do Windows.

## Contrato congelado em `contract.rs`

- executável oficial direto (`bin/larp.exe` ou `bin/larp-znver5.exe`), sem
  usar `larp-launcher.exe` para jogar;
- argumentos na ordem do upstream:
  `run`, `Z:\game\game_scarlett_master.exe`, `--execute`, `--console`,
  `series-x|series-s`, `--config`, `Z:\state\lmb.toml`, `--progress-file`,
  `Z:\state\logs\prewarm-progress.json`, `--`;
- diretório de trabalho `/port`;
- ambiente mínimo do motor: apenas `LARP_CACHE_DIR=Z:\state\cache` e
  `LARP_DATA_DIR=Z:\saves` (nenhuma variável de tuning `LARP_*` adicional);
- paths de sandbox e layout do port em `~/.local/share/sen614-fusion/ports/larp_more_better`;
- schemas de configuração (`directory`, `save_directory`, `console`) e estado
  de versões (`current`, `previous`).

## Decisões mantidas para as próximas fases

- O `larp-more-better` será um port separado (terceiro port), preservando
  Xmem e larp-xmem.
- O ZIP `dropin` não será usado; instalação usa o ZIP completo v0.8.1.
- Saves ficam separados por port; não haverá migração automática.
- Atualização online automática fica para fase posterior; primeiro fica
  versão fixa + instalação manual + rollback.
- O cadeado “Abandonado” continua apenas em Xmem/larp-xmem.

## Arquivos desta fase

- `apps/fusion/src/ports/larp_more_better/mod.rs`
- `apps/fusion/src/ports/larp_more_better/contract.rs`
- `apps/fusion/src/ports/mod.rs` (declaração do módulo)
