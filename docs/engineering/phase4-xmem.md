# Fase 4 — Xmem isolado no Fusion

Data: 2026-12-24

## Estrutura

O port Xmem vive em `apps/fusion/src/ports/xmem/`, isolado do Hermes:

- `contract.rs` — constantes, configuração, estado de versões, montagem de
  comando/ambiente e `run.conf`.
- `game.rs` — validação da pasta do jogo no host (Python isolado, caminho
  passado como argumento).
- `saves.rs` — validação do layout de saves XMEM.
- `profiles.rs` — perfis, presets gráficos e biblioteca de perfis.
- `artifacts.rs` — validação dos artefatos e do prefixo Windows 11.
- `git.rs` — sincronização/validação do checkout fixado.
- `proton.rs` — download/verificação do GE-Proton11-16 fixado.
- `toolchains.rs` — Rustup e toolchains 1.98.1/1.100.1 com alvo Windows.
- `graphics.rs` — leitura do estado RADV/Proton e aplicação na linha de
  comando sem alterar o contrato v1.
- `install.rs` — detecção/adoção, instalação nova, launch, update pela main,
  rollback e logs.

## Adoção da instalação v1

Ordem de detecção:

1. instalação própria do Fusion em `~/.local/share/sen614-fusion/ports/xmem/root`;
2. instalação v1 em `~/.local/share/victory-xmem-launcher`.

Se a instalação v1 for válida, ela é usada **no lugar**, sem mover nem apagar
arquivos. A configuração do Fusion fica em
`~/.local/share/sen614-fusion/ports/xmem/config.toml`; quando ela ainda não
existe, os campos de jogo/saves/gráficos são importados de
`<raiz v1>/config.toml` somente para leitura. O `config.toml` do v1 não é
reescrito pela importação.

O estado de versões e os artefatos do v1 são validados; um `run.conf` do
checkout só é atualizado quando o usuário efetivamente inicia o jogo.

## Instalação nova

1. Preflight e confirmação de dependências via Polkit no host.
2. Catálogos do Fusion (base do core + extras do Fusion).
3. GE-Proton11-16 fixado por SHA-512.
4. Checkout no commit inicial `b581f7e0...` via Git no host.
5. Rustup pinado do core + toolchains 1.98.1 (com alvo Windows) e 1.100.1.
6. `setup.sh` nas etapas `sdk`, `dlls`, `mesa`, `vkd3d`, `wine`, `prefix`,
   `victory`, `fsr4`.
7. Prefixo Windows 11 + `wineserver -w`.
8. Validação dos artefatos e hashes fixos.

## Execução

O comando final preserva o contrato v1:

- `unshare --user --map-current-user --keep-caps --mount --propagation private`
  + montagem somente leitura do jogo + `setpriv`;
- `bash <checkout>/run.sh play [opções operacionais] VICTORY_DATA_DIR=... VICTORY_GAME_DIR=...`;
- ambiente `PROTON`, `CARGO_HOME`, `RUSTUP_HOME`, `UM_LAUNCHER_PID`,
  `MANGOHUD`/`MANGOHUD_CONFIG` quando aplicável, `RUST_LOG` removido;
- estado RADV/Proton de `graphics-runtime/xmem.toml` aplicado como na v1;
- em Flatpak, tudo passa por `flatpak-spawn --host` com ambiente e diretório
  preservados via wrapper `/usr/bin/env` + `cd && exec`.

## Operações disponíveis no Fusion

- verificar status e adoção (`--xmem-status`);
- simular a montagem do comando sem iniciar o jogo (`--xmem-dry-run`);
- validar/salvar pasta do jogo e pasta de saves opcional;
- instalar Xmem (com confirmação de pacotes);
- jogar (modo `play`; os modos `shaders`/`warm` existem na API);
- atualizar pela branch `main` (novo checkout + preparação + ativação);
- restaurar versão anterior preservando saves/configs;
- logs de execução em `~/.local/share/sen614-fusion/logs/xmem/`.

## Verificações desta fase

- Testes golden de argv, ambiente, cwd, wrapper Flatpak, `unshare`, `run.conf`,
  versões, perfis, saves, artefatos e Git.
- `sen614-fusion --xmem-status` detectou a instalação v1 real e o commit
  anterior.
- `sen614-fusion --xmem-dry-run` validou Git, artefatos, jogo, saves e montou
  o comando completo sem iniciar o jogo.
- O lançamento real do jogo não foi executado pelo agente; fica para teste
  manual do usuário na janela do Fusion.
