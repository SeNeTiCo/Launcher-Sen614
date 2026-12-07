# Fase 3 — seleção, preparação e execução

A Fase 4 passou a selecionar o checkout ativo por estado transacional e registra
seu commit nos logs; veja [atualizações e rollback](UPDATES.md).

## Objetivo e entrega

Implementar o backend Rust para selecionar a pasta do jogo, preparar shaders e
pipelines pelos scripts originais, executar o perfil auditado e acompanhar os
processos sem ocupar a futura interface gráfica. A execução completa com jogo
real permanece pendente; nenhum jogo foi iniciado nesta fase de desenvolvimento.

## Comandos

Exemplo para um diretório novo de instalação, separado do projeto e da referência:

```bash
BIN="$HOME/Área de trabalho/laucher-xmen/target/release/victory-xmem-launcher"
INSTALL="$HOME/.local/share/victory-xmem-launcher"
GAME_DIR="/mnt/Jogos/Grand Theft Auto VI/game"

"$BIN" --validate-game "$GAME_DIR"
"$BIN" --select-game "$INSTALL" "$GAME_DIR"
"$BIN" --install "$INSTALL"
"$BIN" --prepare "$INSTALL"
"$BIN" --play "$INSTALL"
```

Substitua GAME_DIR pela pasta real. `--validate-game` é somente leitura;
`--select-game` grava apenas a configuração própria. `--install` faz downloads,
compilação e configuração, conforme INSTALLATION.md. Se faltarem pacotes,
exige a opção explícita `--allow-system-packages` e autorização Polkit.
`--prepare` e `--play` iniciam processos reais quando usados em instalação pronta;
eles NÃO foram executados no ambiente funcional durante os testes desta fase.

O backend recusa executar a instalação funcional de referência ou usá-la como
raiz do novo launcher. Não há importação automática dos saves da referência.

## Validação e persistência

A pasta precisa conter um executável game_scarlett_master.exe PE x86-64,
shaders.rpf não vazio e MicrosoftGame.config com um único TitleId hexadecimal
não zero. O manifesto aceita a capitalização real MicrosoftGame.Config;
DTD e referências no TitleId são recusados. O XML tem limite de 128 KiB.
Essa verificação básica não certifica integridade nem completude de todo o jogo.

O caminho canônico é salvo em INSTALACAO/config.toml. Espaços, acentos, aspas e
caracteres de shell são tratados como dados. Caminhos não UTF-8, controles e
barras invertidas são rejeitados por incompatibilidade com o mapeamento Wine.
Os arquivos originais do jogo não são modificados pelo fluxo de seleção.

O run.conf do checkout gerenciado recebe GAME com escape seguro de aspas;
configurações simples reconhecidas em run.conf.default são preservadas,
inclusive as alterações produzidas pelo menu F1. Linhas com comandos shell
são recusadas sem substituir o arquivo. O limite de leitura é de 64 KiB.

## Execução do perfil auditado

Antes de executar, o backend verifica ambiente compatível, marcador próprio,
registro de instalação concluída, artefatos e hashes, commit aprovado, origem
Git e ausência de alterações em arquivos rastreados. Nenhuma consulta à rede
é necessária para jogar. Não há instalação automática nesse fluxo.

Executa Bash com argumentos estruturados para o run.sh original, sem alterar o
código do xmem. Usa o Proton privado e o RADV modificado preparados pelo
instalador. Variáveis herdadas que poderiam substituir binários, selecionar
outro Wine ou adicionar parâmetros de outra sessão são removidas.

Perfil reproduzido:

```text
CONSOLE=series-x
VICTORY_PRESET=potato
VICTORY_OUTPUT=1920x1080
VICTORY_FRAME_INTERVAL_MS=0
VICTORY_FSR_4K=performance
VICTORY_BVH_BUILDER=0
VICTORY_FIDELITYFX_FRAMEGEN=4
```

A configuração própria aceita:

```toml
[graphics]
frame_generation = "machine_learning"
```

Valores: off (0), standard (1) e machine_learning (4). Arquivos antigos sem
[graphics] recebem o padrão auditado. A disponibilidade real do frame generation
continua dependendo do hardware e do runtime. Não há promessa de FPS.

VICTORY_DATA_DIR é direcionado a INSTALACAO/data, independente do checkout da
versão. O backend não copia saves existentes nem altera a identidade offline
usada originalmente pelo xmem. Caches continuam nos locais do script original.

## Preparação, processos e baixo consumo

--prepare executa shaders e depois warm --used através de run.sh. O xmem decide
quais caches válidos pode reutilizar. warm pode não ter pipelines de gameplay
conhecidos antes da primeira execução do jogo; não se afirma preparação completa
somente porque não há trabalho conhecido.

Um bloqueio do sistema operacional impede instalação, seleção e execução
simultâneas na mesma raiz. O backend também recusa iniciar se houver um scope
um-*.scope ativo; a verificação original do run.sh é preservada.

O trabalho roda em uma thread e envia eventos por uma fila limitada a 128 itens.
Saída visual pode ser descartada se o consumidor estiver lento; o log em disco
recebe os bytes lidos. Cada fragmento de linha tem até 8192 bytes. Contagens de
shaders/pipelines vêm da saída real; não há porcentagens simuladas.

O supervisor verifica somente o encerramento do próprio processo a cada 200 ms,
sem consultas repetidas de RPM, GPU ou processos globais durante gameplay.
SessionEvent::Started sinaliza baixo consumo para play e AppState mantém a
exclusão de operações. Minimizar/restaurar janela e suspender renderização serão
integrados com Iced na Fase 5. Nenhuma interface gráfica existe nesta entrega.

A API Session::cancel pede encerramento do scope próprio identificado pelo PID
do run.sh; o tempo de espera é limitado e existe recurso a SIGKILL para o scope
e grupo de processos próprios. Não usa pkill global nem mata outros Wine.
O PID do launcher é informado ao mecanismo original de supervisão quando esse
mecanismo estiver ativo. A CLI ainda não tem um comando separado de cancelamento;
a API está pronta para o botão da interface.

## Logs e falhas

INSTALACAO/logs contém shaders.log, warm.log e play.log. Cada arquivo é privado
(0600), com rotação em 8 MiB para uma geração .previous.log. Os registros do
launcher incluem horário Unix em UTC, modo, commit e resultado/código de saída.
Os scripts originais também podem produzir logs próprios, com sua política original.

Erros na leitura/gravação do log encerram a sessão supervisionada e são propagados;
não deixam o processo bloqueado indefinidamente em um pipe sem consumidor.
Falhas do jogo não tornam a instalação automaticamente inválida. Erros de
instalação e pré-validação continuam impedindo execução.

## Arquivos e dependências

Criados: src/core/execution.rs, src/models/graphics.rs, src/services/game.rs,
src/services/session.rs, tests/execution.rs e este documento.

Modificados: Cargo.toml/Cargo.lock, src/main.rs, módulos de exportação,
src/models/config.rs, src/core/installation.rs, src/services/processes.rs,
src/services/git.rs, docs/DECISIONS.md e README.md.
A mudança no instalador somente permite reutilizar a criação da raiz gerenciada.
A verificação de execução reutiliza o comando Git restrito, com configurações
globais e monitor externo de arquivos desabilitados.

quick-xml 0.42.0 foi acrescentado para analisar o manifesto estruturalmente sem
executar ou resolver recursos externos; memchr 2.8.3 é dependência transitiva.
Versões e checksums estão no Cargo.lock. Nenhum pacote Fedora foi instalado.

## Verificações e limitações

Verificações obrigatórias aprovadas: rustfmt, cargo check, Clippy com -D warnings,
30 testes locais e build release. Um teste de rede permaneceu ignorado por padrão. Os testes adicionais usam arquivos temporários, Bash para conferir
escapes, printf, false, sleep e head; cobrem persistência, arquivo ausente,
manifesto inválido, configuração insegura, argumentos, progresso, cancelamento,
rotação/falha de log e recusa de instalação incompleta. Não executam scripts do xmem.

A pasta real do jogo também foi validada somente por leitura e apresentou
TitleId 7952987A. O teste de rede da Fase 2 não foi repetido porque esse fluxo
não foi alterado; permanece explicitamente ignorado na suíte offline.

Permanecem pendentes a instalação completa em Fedora limpo, execução real pelo
novo backend, cancelamento com Wine/systemd em gameplay, medição de consumo,
preservação prática de saves e comparação de FPS. Não são substituídos pelos
testes de processos auxiliares. A próxima fase é o sistema de versões aprovadas
e rollback, mediante autorização conforme o documento do projeto.
