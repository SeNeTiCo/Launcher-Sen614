# Log completo, modo terminal e compactação

## Modo terminal durante o jogo

Ao clicar em **Jogar**, a interface entra em modo terminal e exibe apenas dois
botões: **Fechar jogo** e **Copiar log**.

- O terminal mantém em memória um buffer circular fixo de até **100 linhas**
  (com até 1.000 caracteres por linha), com códigos ANSI removidos ao receber
  cada linha.
- Quando a janela é minimizada ou perde o foco (ex.: ao voltar para o jogo), a
  interface pausa a atualização e libera o texto visual da memória.
- Quando a janela está em foco, o terminal atualiza em lotes a cada 1 segundo
  com fonte monoespaçada e rolagem ancorada no final.

## Armazenamento permanente e compactação automática

No modo `play`, o supervisor grava a saída integral apenas em um arquivo privado
(`0600`) `.full.log` (`logs/reference-play.full.log` no patch temporário ou
`logs/play.full.log` na instalação própria), eliminando a gravação duplicada no
log com rotação de 8+8 MiB.

Ao encerrar o jogo:
1. Qualquer `.txt` temporário de cópia criado durante o jogo é removido.
2. O arquivo `.full.log` é fechado e renomeado atomicamente para um nome com
   timestamp UTC (`<stem>-<unix_utc>-<pid>-<seq>.full.log`).
3. Uma tarefa em segundo plano com prioridade baixa (`nice -n 19` e
   `ionice -c 3`) compacta o arquivo com `xz -9 -e -T1 --memlimit-compress=128MiB
   --stdout` (LZMA2) para um arquivo temporário `.xz.tmp` (`0600`). O xz ajusta
   o dicionário para respeitar o limite de memória de compactação.
4. A integridade é validada com `xz --test`. Somente após validação o arquivo é
   renomeado atomicamente para `.full.log.xz` e o `.full.log` bruto é removido.
5. A política de retenção mantém apenas as **10 sessões compactadas mais
   recentes** em `logs/` e remove automaticamente as mais antigas.

## Cópia como arquivo `.txt` temporário

- **Copiar log** (durante o jogo) / **Copiar log de diagnóstico (.txt)** (com o jogo
  fechado) gera `log-completo.txt` (`0600`) em uma subpasta temporária privada
  (`0700`) de `INSTALACAO/logs`. O exportador lê em blocos de até 64 KiB e
  remove os códigos ANSI enquanto escreve, inclusive em linhas maiores que um
  bloco. A origem é uma cópia da sessão aberta ou o arquivo `.full.log.xz`
  mais recente. O xz também recebe o limite de 128 MiB ao descompactar, tanto
  na exportação quanto na verificação de integridade.
- O TXT compartilhado preserva mensagens técnicas, erros, avisos, versões,
  configurações, horários, estatísticas de memória, quadros, shaders e pipelines.
  Caminhos pessoais recebem marcadores como `<GAME>`, `<SAVES>` e
  `<INSTALLATION>`. A lista de outros programas abertos é removida.
- O filtro também oculta nomes conhecidos de usuário e máquina, e-mails,
  URLs e valores de campos de credenciais e identificadores pessoais.
  Nomes de arquivos-fonte com posição, hashes de shader e identificadores de
  interfaces de programação são preservados para diagnóstico.
- O buffer de cada registro é limitado a 64 KiB. Um registro maior
  recebe uma indicação explícita de omissão no TXT. Os arquivos locais guardam
  a saída integral para análise local. Formatos novos de mensagens podem
  exigir ajustes nas regras de anonimização.
- Coloca a URI do arquivo (`text/uri-list`) na área de transferência Wayland via
  `wl-copy`, permitindo colar diretamente como anexo (`Ctrl+V`) em chats/IAs na
  nuvem sem travar o navegador.
- A pasta e seu `.txt` são removidos quando uma nova cópia é gerada, ao
  encerrar o jogo ou ao fechar o launcher normalmente.
- Se a compactação `.xz` ainda estiver em andamento logo após fechar o jogo, o
  launcher avisa para tentar novamente em instantes.
- **Abrir pasta dos logs**: abre `INSTALACAO/logs` no gerenciador de arquivos.

Arquivos: `src/services/log_copy.rs`, `src/services/session.rs`, `src/ui.rs`,
`src/ui/worker.rs`, `src/ui/view.rs` e este documento.
