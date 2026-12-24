# Fase 6 — Benchmark e paridade de desempenho v1 × Fusion

Data: 2026-12-24

## Critério de aceite (definido na Fase 0)

- argv, cwd, ambiente, configs e scripts do larp-xmem idênticos aos do v1;
- FPS médio e 1% low do Fusion dentro de ±2% do baseline v1 ou dentro da
  variação entre 3 execuções do v1 (o que for mais permissivo);
- sem novo stutter perceptível e sem regressão no tempo de inicialização.

O baseline numérico manual da Fase 0 não foi coletado (pendência registrada).
Ele precisa ser medido agora no mesmo hardware/jogo/config ou ter dispensa
explícita do usuário para fechar o gate da Fase 6.

## Evidência automatizada de contrato

- Testes golden cobrem argv, cwd, ambiente, wrapper Flatpak, `unshare` e
  script do larp-xmem.
- `sen614-fusion --xmem-dry-run` na instalação v1 adotada mostrou:
  - `CONSOLE=series-x`;
  - `VICTORY_DATA_DIR=Z:\home\...`;
  - `VICTORY_GAME_DIR=Z:\run\media\...`;
  - `PROTON`/`CARGO_HOME`/`RUSTUP_HOME` apontando para o runtime v1;
  - `RUST_LOG` removido.
- `sen614-fusion --larp-dry-run` na instalação v1 adotada mostrou o comando
  `systemd-inhibit` + script `larpcity-launch.sh` com pacote, estado, jogo,
  d3dcompiler, Proton, Mesa, prefixo e saves vindos do runtime v1.
- O comando do Xmem recebeu extensão explícita de console (`CONSOLE=`),
  mantendo o restante do contrato v1.
- O script do larp-xmem mantém o comando original quando Series X; para
  Series S acrescenta `--console series-s` após o caminho do jogo.
- Nenhum arquivo da instalação v1 foi alterado pelos dry-runs; o executável
  do larp-xmem continua com SHA-256
  `3e8358c7160e8b40ca5086005ff1aa78611019a81aaf75048d2b7f04107fe45f`.

## Coleta manual necessária

Realizar 3 execuções do v1 e 3 do Fusion com o mesmo jogo, save, perfil,
config gráfica, sessão de desktop e MangoHud habilitado:

| Execução | FPS médio | 1% low | Frame time | Inicialização | Observações |
|---|---:|---:|---:|---:|---|
| v1 — 1 | | | | | |
| v1 — 2 | | | | | |
| v1 — 3 | | | | | |
| Fusion — 1 | | | | | |
| Fusion — 2 | | | | | |
| Fusion — 3 | | | | | |

Também registrar:

- hash/estado do runtime v1 usado;
- comando/ambiente (já conferidos por dry-run);
- logs em `~/.local/share/sen614-fusion/logs/larp_xmem/` e
  `~/.local/share/sen614-fusion/logs/xmem/`.

Se o Fusion ficar dentro da margem, o gate de desempenho é aprovado. Se
houver regressão, investigar antes de seguir para a Fase 7.
