# Fase 5 — larp-xmem isolado no Fusion + migração do v1

Data: 2026-12-24

## Estrutura

`apps/fusion/src/ports/larp_xmem/`:

- `contract.rs` — versão `v1.3.1-linux-rc.4`, commit fixado, URL/hashes
  oficiais, estado de versões, configuração, backup de config e montagem do
  comando `systemd-inhibit`/script.
- `runtime.rs` — dependência do runtime Xmem (d3dcompiler da base
  `6d35379e...`, Mesa/RADV base ou selecionado, GE-Proton e prefixo).
- `install.rs` — detecção/adoção v1, instalação do ZIP oficial, validação de
  pacote/manual, seleção de saves, launch, rollback e logs.
- `config/larpcity-launch.sh` — cópia fiel do script v1 (bwrap, binds,
  variáveis de ambiente e linha final do Wine/LarpCity).

## Adoção e migração

- O larp-xmem depende do Xmem estar instalado/adotado no Fusion.
- Quando o Xmem está na instalação v1 adotada, o larp-xmem usa
  `<raiz v1>/ports/larpcity` no lugar (incluindo `versions/`, `state/`,
  `downloads/` e `config.toml`), sem mover nem apagar arquivos.
- Configuração de jogo/saves: a pasta do jogo vem da configuração do Xmem
  (importada do v1 para leitura quando necessário); o larp-xmem mantém sua
  configuração própria de instalação manual e pasta de saves em
  `ports/larpcity/config.toml`.
- Antes de sobrescrever `config.toml` do larp-xmem, é criado
  `config.toml.launcher-backup` se ainda não existir.
- Caminhos manuais e piloto v1 (`larpcity-rc4-piloto`) continuam aceitos.
- A instalação gerenciada usa `versions.toml` com versão atual/anterior;
  rollback restaura a versão anterior preservando saves/config.

## Instalação nova

1. Verifica runtime base do Xmem.
2. Dependências do Fusion via Polkit (catálogo base + `larpcity_runtime`).
3. Download do ZIP oficial fixado e verificação SHA-256.
4. Extração restrita via Python no host (somente `Larp/`, sem traversal,
   symlink ou limites excedidos).
5. Validação do `bin/larp.exe` por SHA-256 e do carregador FidelityFX.
6. Importação opcional de dados do piloto v1.
7. Estado inicial em `ports/larpcity/versions.toml`.

## Execução

- `systemd-inhibit --what=sleep:idle --mode=block --who=LarpCity RC.4 --why=Jogo em execução /usr/bin/bash -c <script> sen614-larpcity ...`
  com os mesmos 8 argumentos do v1: pacote, estado, jogo, compiler, Proton,
  Mesa, prefixo e saves.
- O script mantém `bwrap`, montagem somente leitura do jogo, exposição
  controlada de PulseAudio/controles/renderD128, `VK_DRIVER_FILES` reescrito,
  `LARP_*`, `VKD3D_CONFIG`, `LARP_DSTORAGE_*`, instalação das DLLs e execução
  `wine /port/bin/larp.exe run "Z:\game\game_scarlett_master.exe" --execute`.
- Em Flatpak, tudo passa por `flatpak-spawn --host`; o wrapper preserva cwd.
- Logs de execução do Fusion em `~/.local/share/sen614-fusion/logs/larp_xmem/`.

## Perfil do console e configuração mínima

O Fusion expõe apenas o que é necessário para o usuário leigo:

- **Pasta do jogo global** no menu **Configurações** (canto superior direito),
  compartilhada por todos os ports e migrada automaticamente do Xmem/v1 para
  `~/.local/share/sen614-fusion/config.toml`.
- **Pasta de saves por port**, opcional e com padrão automático, para evitar
  misturar formatos diferentes.
- **Perfil do console por port** (`Series X` padrão ou `Series S`).

- No Xmem, o perfil vira `CONSOLE=series-x|series-s` na linha de comando do
  `run.sh`; Series S também ajusta os valores ocultos exigidos pela validação
  antiga (geração de quadros desligada, FSR 4 desligado, saída 1080p).
- No larp-xmem, o perfil Series S acrescenta `series-s` como nono argumento
  do script, que passa `--console series-s` ao `larp.exe` depois do caminho
  do jogo. Series X não acrescenta argumento e preserva o comando original.
- Resolução, presets gráficos, FSR, frame generation e ajustes avançados não
  são expostos no Fusion; ficam nos menus dos ports.
- Instalação manual do larp-xmem, rollback, versões, caminhos técnicos e logs
  detalhados ficam recolhidos em “Opções avançadas”.

## Verificações

- Testes golden do argv/script/ambiente, estado/rollback, backup de config,
  validação manual, hash de pacote, runtime Mesa/Proton e separação jogo/port.
- Na instalação v1 real:
  - `--larp-status` detectou o pacote v1.3.1 adotado no lugar;
  - `--larp-dry-run` validou runtime Xmem base, jogo, saves e montou o comando
    completo sem iniciar o jogo.
- O lançamento real do jogo não foi executado pelo agente; fica para teste
  manual na aba `larp-xmem` do Fusion.
