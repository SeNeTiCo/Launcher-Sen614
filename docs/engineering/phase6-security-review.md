# Fase 6 — Revisão de segurança do Fusion

Data: 2026-12-24

## Escopo revisado

- `apps/fusion` (UI, preflight, catálogos, port Xmem, port larp-xmem,
  analisador de atualização e configuração global);
- `crates/sen614-core` usado pelo Fusion e Hermes;
- manifesto Flatpak atual.

## Pontos verificados

| Área | Situação |
|---|---|
| Código `unsafe` | Proibido no workspace (`unsafe_code = "forbid"`) |
| Permissões Flatpak | Permissões existentes (`home`, `flatpak-spawn`, rede, DRM e sockets gráficos) mais `--device=input` para leitura de controles/gamepads via evdev |
| Controle/gamepad | Leitura somente de dispositivos com botões de gamepad; threads bloqueantes por dispositivo (sem polling contínuo), reconexão automática e navegação compartilhada entre Hermes e Fusion |
| Comandos no host | Todos via `host::command`/`env_command`/`env_command_in`; ambiente e cwd preservados |
| Interpolação de shell | Caminhos validados e passados como argumentos posicionais; scripts recebem `$1..$9` com aspas; sem concatenação de entrada do usuário em comandos |
| Download de pacotes | HTTPS obrigatório, hashes fixos (SHA-256/512), redirecionamento restrito a HTTPS, limite de tamanho e arquivo parcial |
| Atualização do larp-xmem | API do GitHub em HTTPS, asset apenas do repositório oficial, URL exata `github.com/larpcity/larp/releases/download/...`, `digest` SHA-256 obrigatório, limite de 8 MiB na resposta |
| Extração de ZIP/tar | Validação de caminhos, limites de entradas/tamanho e rejeição de symlink/traversal no LarpCity; validação de entradas no Proton |
| Pacotes do sistema | Catálogos locais embutidos, allowlist derivada localmente, `pkexec` no host, nenhum nome de pacote vindo da rede |
| Git | Origem fixada, commit fixado, hooks/fsmonitor desabilitados, protocolo `ext` bloqueado, working tree limpo e preservação de alterações locais |
| Scripts | `scripts.rs` materializa apenas em diretório `0700`, arquivo `0700`, rejeita symlink e arquivo não regular; script oficial do larp vai embutido no binário |
| Logs | Core abre logs com validação de symlink/hardlink/proprietário; logs do Fusion em diretório `0700` e arquivos `0600` |
| Configuração | TOML com `deny_unknown_fields` onde aplicável, limite de tamanho, backup antes de sobrescrever config do larp-xmem, caminho absoluto para pasta do jogo |
| Saves | Validação de layout e separação da pasta do jogo/port; backup antes de update gerenciado |
| Devtools | Fora do Git/release; nunca compilado no build normal |

## Riscos residuais / aceitos

1. **Sandbox fraco por design:** o app usa `flatpak-spawn --host` e
   `--filesystem=home`; comandos do port rodam no host com privilégios do
   usuário. É necessário para compilar/executar ferramentas nativas e é
   anterior a esta fase.
2. **Caminhos externos:** não há permissão Flatpak para `/run/media` etc.;
   a validação/execução ocorre no host. Volumes precisam estar montados e
   desbloqueados.
3. **Atualização do larp-xmem:** a integridade depende do `digest` SHA-256
   publicado pela API do GitHub sobre HTTPS, sem assinatura adicional do
   manifesto (mesmo modelo do v1). Comprometimento da conta/repositório
   oficial permanece fora do controle local.
4. **Fontes de terceiros:** Xmem vem de commit Git fixado do upstream;
   LarpCity vem de ZIP oficial fixado; o comportamento do runtime do port
   continua sendo responsabilidade dos projetos originais.
5. **Flatpak final:** permissões e execução dentro do Flatpak instalado só
   serão testadas na Fase 7.
