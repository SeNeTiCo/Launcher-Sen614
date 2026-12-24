# Contrato funcional do Sen614 v1 (legado) para o Fusion

Referência: tag `legacy-v1` (`4c495cc4d7229d5ada66e4469075812bbb8e0f53`).
Este documento é a especificação de comportamento a preservar nos módulos
isolados do Fusion. Ele não autoriza copiar a UI ou o motor global do v1.

## 1. Raízes de dados e configuração

- Root padrão do app v1: `$XDG_DATA_HOME/victory-xmem-launcher` ou
  `~/.local/share/victory-xmem-launcher`.
- Instalação de referência antiga que deve ser preservada:
  `~/.local/share/LauncherDoRafa/xmem` (o v1 já rejeitava sobrescrever esse
  caminho).
- Dentro do root v1:
  - `config.toml` — configuração do app/port;
  - `version-state.toml` — versões atual/anterior do Xmem;
  - `versions/<commit>/` — checkouts e builds;
  - `runtimes/GE-Proton.../` — Proton verificado;
  - `toolchains/{cargo,rustup}/` — toolchains Rust;
  - `graphics-runtime/` — seleção/rollback de RADV e Proton;
  - `ports/larpcity/` — versão, estado, config e logs do LarpCity;
  - `source.git/`, `logs/`, `downloads/`, `data/`, `install.lock`.
- Config v1 relevante: `game_directory`, `save_data_directory`,
  `use_existing_environment`, `existing_port_directory`, `active_profile_id`,
  `graphics` (`frame_generation`, `preset`, `overrides`),
  `mangohud_total_fps`, idioma, preferências de suporte.
- O v1 também suportava instalação local do LarpCity/piloto fora do root
  gerenciado; a migração do Fusion deve detectar e preservar sem apagar.

## 2. Xmem — instalação

- Origem: `https://github.com/lobomfz/VIctory-xmem`.
- Commit inicial: `b581f7e0a8086158953a64068ba29305d5450d68`.
- Base gráfica historicamente referenciada:
  `6d35379e9622b490ffcd1ff6b77da212c4554aa5`.
- GE-Proton fixado:
  - nome: `GE-Proton11-16-x86_64`;
  - URL: release oficial `GloriousEggroll/proton-ge-custom` tag `GE-Proton11-16`;
  - SHA-512:
    `ea6d7c8b0f9f1bda56d89887674491cdf23f197b23be6c559e932469c47216dd321ca2bc7d12d4f63bc985e2e9b390464749bbb421b7d30026fa4b8fda264822`;
  - extração para `runtimes/GE-Proton11-16-x86_64`, com validação de
    caminhos e arquivos `files/bin/wine`, `files/bin/wineserver`,
    `files/lib/wine/x86_64-windows/amdxc64.dll` e marcador
    `.verified-extraction`.
- Rust:
  - instalado em `toolchains/{cargo,rustup}`;
  - versões `1.98.1` (com alvo `x86_64-pc-windows-msvc` e componentes
    `rustfmt`, `clippy`, `rust-docs`) e `1.100.1` (mesmos componentes).
- Ordem de preparação do checkout (`setup.sh`):
  `sdk`, `dlls`, `mesa`, `vkd3d`, `wine`, `prefix`, `victory`, `fsr4`.
  Ambiente: `PROTON`, `CARGO_HOME`, `RUSTUP_HOME`, `PATH` privado.
- Após o `setup.sh`: prefixo Windows 11 via
  `files/bin/wine winecfg -v win11` e `wineserver -w`, usando
  `WINEPREFIX`, `WINESERVER` e `LD_LIBRARY_PATH` do Proton.
- Validação obrigatória de artefatos inclui:
  `target/x86_64-pc-windows-msvc/release/victory.exe`,
  `deps/mesa-inst/...`, `deps/dxc/dxcompiler.dll`, `deps/dxil.dll`,
  `local/prefix/system.reg`, DLLs em `local/prefix/drive_c/windows/system32/`
  e hashes SHA-256 fixos de FSR4/`amdxcffx64.dll`;
  `system.reg` precisa confirmar Windows 11 (build >= 22000).

## 3. Xmem — execução

- Modos de execução: `shaders`, `warm`, `play`.
- Comando base:
  `bash <checkout>/run.sh <modo> <argumentos gráficos operacionais> VICTORY_DATA_DIR=<Windows path> VICTORY_GAME_DIR=<Windows path>`.
- Ambiente obrigatório:
  - `PROTON=<root>/runtimes/GE-Proton11-16-x86_64`;
  - `CARGO_HOME=<root>/toolchains/cargo`;
  - `RUSTUP_HOME=<root>/toolchains/rustup`;
  - `UM_LAUNCHER_PID=<pid do launcher>`;
  - `RUST_LOG` removido;
  - `VICTORY_DATA_DIR` aponta para `save_data_directory` ou `<root>/data`,
    convertido para caminho Windows `Z:\...`;
  - `VICTORY_GAME_DIR` aponta para a pasta do jogo validada.
- Diretório de trabalho: checkout do port.
- No modo `play`, MangoHud é aplicado quando `mangohud_total_fps` está ativo.
- `run.conf` do checkout recebe `GAME='<caminho>'`; migração de
  `run.conf` só aceita chaves presentes em `run.conf.default` e valores
  restritos.
- A execução do jogo é protegida por namespace:
  `unshare --user --map-current-user --keep-caps --mount --propagation private`
  + `mount -o rbind,ro,recursive` na pasta do jogo + verificação `findmnt` de
  `ro` + `setpriv --bounding-set=-all --inh-caps=-all --ambient-caps=-all --no-new-privs`.
- A supervisão de sessão usa escopos de usuário `um-*.scope` e verifica se já
  existe sessão ativa antes de instalar/atualizar/executar.
- Validação do jogo: `game_scarlett_master.exe` (PE x86-64), `shaders.rpf`
  não vazio e `MicrosoftGame.config` com `TitleId` hexadecimal; pasta precisa
  ser caminho UTF-8 sem `\`.
- Validação de saves XMEM: estrutura
  `<root>/<TITLE_ID>/saves/0009000000000001/...` com `manifest` e versões
  válidas; suporta também caminho manual de saves.

## 4. Xmem — atualização, rollback e perfis

- O v1 mantém `version-state.toml` com versão atual e anterior.
- Possui atualização de port, rollback, perfis/configurações gráficas e
  rollback dos componentes gráficos (RADV/Proton) em `graphics-runtime/`.
- Atualizações gerenciadas usam validação de revisão, locks e snapshots;
  o Fusion deve preservar a paridade definida na Fase 0 sem alterar o runtime
  em execução.

## 5. LarpCity / larp-xmem — instalação

- Versão base: `v1.3.1-linux-rc.4`;
- commit: `8e011c6809c5e4c0c1b7277e6011064da3fc4e16`;
- pacote oficial:
  `larp-v1.3.1-linux-rc.4-linux-FULL.zip` (release `larpcity/larp`);
- hashes fixos:
  - ZIP SHA-256 `563c92d63fa9481085730c0edcd50ebd93394a82161132ee13f04791655cb1ef`;
  - executável `Larp/bin/larp.exe` SHA-256
    `3e8358c7160e8b40ca5086005ff1aa78611019a81aaf75048d2b7f04107fe45f`.
- Depende do runtime Xmem (`deps/d3dcompiler_47.dll`, base gráfica
  `6d35379e9622b490ffcd1ff6b77da212c4554aa5`, Proton/RADV selecionados).
- Extração validada: somente entradas sob `Larp/`, sem traversal/symlink,
  limites de entradas e tamanho; valida `bin/larp.exe` e
  `bin/fsr/amd_fidelityfx_loader_dx12.dll`.
- Instalação vai para `ports/larpcity/versions/<tag>/Larp`; dados em
  `ports/larpcity/state`; configuração/estado em
  `ports/larpcity/config.toml` e `ports/larpcity/versions.toml`.
- Suporta instalação manual do pacote Linux FULL e importação de dados do
  piloto `larpcity-rc4-piloto`.
- Atualizações gerenciadas preservam versão anterior e cópia de recuperação
  dos saves; rollback não restaura saves automaticamente.

## 6. LarpCity / larp-xmem — execução (contrato crítico de desempenho)

- Iniciado via `systemd-inhibit --what=sleep:idle --mode=block` chamando
  `/usr/bin/bash -c <script>` com argumentos:
  `package`, `state`, `game`, `compiler`, `proton` (`<proton>/files`),
  `mesa`, `prefix`, `save`.
- O script `config/larpcity-launch.sh`:
  - exige `game_scarlett_master.exe`, `wine` executável, X11/XWayland
    (`DISPLAY` e `XAUTHORITY`), `/dev/dri/renderD128`;
  - monta um sandbox `bwrap --unshare-all --die-with-parent --clearenv` com
    bind somente leitura de `/usr`, `/etc`, `/sys`, jogo, Proton, pacote,
    compiler e Mesa; bind gravável de estado/saves; exposição controlada de
    PulseAudio, controles e `renderD128`;
  - reescreve `radv.json` para apontar `library_path` para
    `/xmem-mesa/lib64/libvulkan_radeon.so` e define `VK_DRIVER_FILES`;
  - ambiente: `HOME=/state/home`, `PATH=/usr/bin:/bin`, `XDG_CONFIG_HOME`,
    `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_RUNTIME_DIR`, `WINEPREFIX`,
    `WINESERVER`, `LD_LIBRARY_PATH=/proton/lib/x86_64-linux-gnu`,
    `WINEDEBUG` (padrão `-all`), `LARP_DATA_DIR=Z:\saves`,
    `LARP_CACHE_DIR=Z:\state\cache`, `LARP_FSR_PATH=Z:\port\bin\fsr`,
    `LARP_AMD_GLASS_PREPASS=1`,
    `VKD3D_CONFIG=pipeline_library_app_cache`,
    `LARP_DSTORAGE_WORKERS=<nproc*2/3 limitado a 4..16>`,
    `LARP_DSTORAGE_STAGING_MB=128`, `LARP_DSTORAGE_CACHE_GB=64`;
  - instala DLLs de Proton (`dxgi.dll`, `d3d12.dll`, `d3d12core.dll`) e
    `d3dcompiler_47.dll`, configura `win11` para `larp.exe`, aplica
    `WINEDLLOVERRIDES=dxgi,d3d12,d3d12core,d3dcompiler_47=n,b` e executa:
    `/proton/bin/wine /port/bin/larp.exe run "Z:\game\game_scarlett_master.exe" --execute`.
- Estado/locks impedem execução concorrente e protegem a versão ativa.
- Qualquer adaptação no Fusion deve preservar essa cadeia (ou justificar
  tecnicamente a diferença e comprovar ausência de regressão no benchmark).

## 7. Componentes gráficos (RADV/Proton)

- Estado por port em `graphics-runtime/{xmem,larpcity}.toml`.
- Seleção de Proton validada por presença de `wine`, `wineserver`, DLLs
  vkd3d-proton e DXVK.
- Seleção de RADV/Mesa validada por hash SHA-256 de
  `lib64/libvulkan_radeon.so`, presença do ICD `radeon_icd.x86_64.json` e
  teste com `vulkaninfo --summary` confirmando driver `radv`.
- Operações suportadas no v1: adotar/restaurar RADV, atualizar/restaurar
  Proton, seguir RADV, memorizar/restaurar combinação funcional.
- O Fusion deve preservar esse estado e não substituir o driver Mesa do
  sistema.

## 8. O que precisa mudar no Fusion (e o que não pode mudar)

### Deve ser adaptado para Flatpak/multi-distro

- `src/services/dnf.rs` (Fedora-only) → catálogos lógicos por família de
  distro e `PackageManager` do core.
- Comandos diretos `/usr/bin/...` → `host::command`/`flatpak-spawn --host`
  quando dentro do Flatpak; ambiente e cwd explícitos.
- `pkexec`/Polkit chamado no host, com allowlist local.
- Caminhos internos do app Flatpak não podem ser passados ao host; scripts
  precisam ser materializados em diretório visível do usuário.
- Raízes/paths do v1 devem ser detectados e migrados/adaptados sem apagar a
  instalação original; instalações novas do Fusion usam raiz própria.
- Validar disponibilidade/versões no host (`pkg-config`, binários,
  `libdrm >= 2.4.133`, `wayland-protocols >= 1.49`, etc.) antes de baixar ou
  construir; bloquear com motivo claro.

### Não pode mudar sem justificativa e benchmark

- Comandos e ordem de build/execução do Xmem e larp-xmem;
- hashes/URLs de componentes oficiais;
- script de execução do LarpCity e variáveis de ambiente acima;
- caminho do jogo tratado como somente leitura e proteção por namespace;
- seleção/runtime de Proton/Mesa/RADV e caches;
- dados de saves e prefixos existentes.

## 9. Observações do ambiente local (Fase 0)

- Existe instalação v1 em `~/.local/share/victory-xmem-launcher` com Xmem
  ativo/anterior, runtime, toolchains e LarpCity; ela deve ser preservada
  intacta.
- A pasta de jogo configurada no v1 está em volume removível fora de `$HOME`
  (`/run/media/...`), o que exige decisão específica de acesso no Flatpak do
  Fusion (permissão restrita ou validação/execução via host).
- Logs e artefatos antigos não devem ser incluídos em relatórios públicos;
  caminhos pessoais devem ser tratados como dados locais.
