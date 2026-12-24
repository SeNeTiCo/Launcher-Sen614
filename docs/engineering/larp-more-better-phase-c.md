# larp-more-better no Fusion — Fase C: execução via Proton/bwrap

Data: 2026-12-24

## Entregue

- `apps/fusion/src/ports/larp_more_better/config/larp_more_better-launch.sh`
  - mesmo padrão de isolamento do larp-xmem:
    - `bwrap --unshare-all --die-with-parent --clearenv`;
    - pacote e jogo montados somente leitura;
    - estado e saves graváveis;
    - RADV/Mesa via `VK_DRIVER_FILES`;
    - PulseAudio e controles expostos de forma controlada;
    - X11/XWayland via `DISPLAY`/`XAUTHORITY`.
  - prefixo Wine próprio (`prefix-larp-more-better`);
  - instala `dxgi.dll`, `d3d12.dll`, `d3d12core.dll` do Proton e
    `d3dcompiler_47.dll` da base Xmem;
  - configura `AppDefaults` Windows 11 para `larp.exe` e
    `larp-znver5.exe`;
  - escolhe a variante chamando `bin/larp.exe cpu-variant` dentro do próprio
    runtime, com fallback para `bin/larp.exe`;
  - executa somente o motor oficial com:
    - `run "Z:\game\game_scarlett_master.exe" --execute --console ...`;
    - `--config "Z:\state\lmb.toml"`;
    - `--progress-file "Z:\state\logs\prewarm-progress.json"`;
    - `--` no final;
  - ambiente do motor limitado a `LARP_CACHE_DIR` e `LARP_DATA_DIR`;
    nenhuma variável de tuning `LARP_*` é injetada.
- `apps/fusion/src/ports/larp_more_better/launch.rs`
  - `build_launch_spec` com `systemd-inhibit` + script embutido;
  - `dry_run_lines` agora valida runtime, pacote, jogo, saves, console e
    imprime o comando/ambiente completo do wrapper e do contrato do motor;
  - `launch` executa o wrapper, grava logs em
    `~/.local/share/sen614-fusion/logs/larp_more_better/` e devolve
    `LaunchOutcome`;
  - testes golden de argv/script/console e checagem de ambiente mínimo.
- `mod.rs` passa a exportar `launch`, `dry_run_lines`, `LaunchParams` e
  `build_launch_spec`.

## Contrato preservado

- Nenhum binário do `larp-more-better` é alterado.
- `lmb.toml` fica no estado do port e é lido/escrito pelo próprio motor/F10.
- Saves continuam em pasta própria do port.
- Xmem e larp-xmem não foram alterados.

## Testes

- `cargo test --workspace --locked`: **128 passed, 0 failed, 1 ignored**
- `cargo clippy --workspace --locked --all-targets -- -D warnings`: limpo
- `cargo fmt --all -- --check`: limpo
- `bash -n larp_more_better-launch.sh`: ok
- Dry-run real com pacote oficial extraído em ambiente descartável: validado
  (ver relatório de execução).

## Pendência manual

- Executar o jogo real pelo Fusion (após a UI da Fase D) ou pelo wrapper para
  confirmar inicialização, áudio, controles e saves no hardware do usuário.
