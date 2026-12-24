# larp-more-better no Fusion — Fase B: instalação, estado e CLI

Data: 2026-12-24

## Entregue

- `apps/fusion/src/ports/larp_more_better/install.rs`
  - dependências do port via catálogo do Fusion + Polkit;
  - download fixado do ZIP oficial v0.8.1 com SHA-256 e tamanho;
  - extração segura via Python (raiz `LarpMoreBetter-0.8.1`, sem traversal,
    symlink, caminho absoluto, entrada duplicada ou limites excedidos);
  - validação de arquivos obrigatórios, `bin/BUILD.txt`, `bin/version.json`
    e hashes de `bin/larp.exe`, `bin/larp-znver5.exe` e `larp-launcher.exe`;
  - espaço mínimo de 2 GiB livres;
  - instalação gerenciada em
    `~/.local/share/sen614-fusion/ports/larp_more_better/versions/v0.8.1/LarpMoreBetter-0.8.1`;
  - instalação manual somente leitura via `validate_manual`/`select_manual`;
  - configuração própria (`directory`, `save_directory`, `console`) com backup
    `config.toml.launcher-backup`;
  - estado de versões `versions.toml` (`current`/`previous`);
  - `rollback` validando o pacote anterior e preservando os dois pacotes;
  - `status()` com detecção de instalação gerenciada/manual e origem Xmem;
  - `dry_run_lines()` validando runtime Xmem, pacote, jogo, saves, console e
    imprimindo o contrato congelado do motor.
- `contract.rs`
  - leitura/escrita de `config.toml` e `versions.toml`;
  - prefixo Wine próprio (`prefix-larp-more-better`) para a Fase C.
- CLI do Fusion:
  - `--lmb-status`
  - `--lmb-dry-run`
  - atualização do texto de uso.
- Testes:
  - validação de pacote/hashes/arquivos regulares;
  - rejeição amigável de caminho manual vazio/ausente;
  - extração maliciosa (traversal, symlink, raiz errada) e extração segura;
  - roundtrip/backup de config e estado;
  - separação de saves/jogo;
  - rollback preservando pacotes;
  - teste de binário para `--lmb-status`.

## Verificação do ZIP real

O ZIP oficial baixado em ambiente descartável passou na validação da extração:
38 entradas, `401660591` bytes, hashes de `larp-launcher.exe`,
`bin/larp.exe` e `bin/larp-znver5.exe` idênticos aos pinos do contrato.

## Fora do escopo desta fase

- Script `larp_more_better-launch.sh` e execução via Proton/bwrap (Fase C).
- UI, capa, Configurar/Log no Fusion (Fase D).
- Atualização online automática (fase posterior).
