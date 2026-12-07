# Fase 4 — versões aprovadas, atualizações e rollback

## Objetivo e resultado

O backend Rust consulta uma fonte explicitamente configurada, autentica um
manifesto de versões aprovadas, prepara um checkout separado e somente então
troca a versão ativa. Conserva a versão anterior e permite rollback local.
A execução da Fase 3 agora lê essa versão ativa, em vez de fixar sempre o commit
inicial. A interface gráfica continua reservada à Fase 5.

Por decisão explícita do usuário nesta fase, **a consulta remota está desativada**
até a definição do repositório do launcher e da chave pública. Não foi configurada
nenhuma fonte real, criada chave de produção ou publicada atualização.

## Confiança e manifesto

O arquivo local INSTALACAO/update-source.toml registra uma única URL HTTPS em
raw.githubusercontent.com e a chave pública Ed25519 de 32 bytes, em 64 dígitos
hexadecimais minúsculos. Esse arquivo é gravado com permissão 0600. A chave
pública é configurada por um comando explícito; nunca é obtida do próprio
manifesto nem aceita automaticamente no primeiro contato com um servidor.

A assinatura destacada fica na mesma URL, com sufixo .sig, e contém exatamente
64 bytes binários. A verificação usa OpenSSL pkeyutl, -verify -rawin -pubin,
com chave DER Ed25519 construída a partir dos bytes públicos. A assinatura é
verificada **antes** de interpretar o TOML. A configuração externa do OpenSSL é
desabilitada nessa verificação. Referência técnica:
https://docs.openssl.org/4.0/man1/openssl-pkeyutl/#ed25519-and-ed448-algorithms

O manifesto tem limite de 128 KiB, esquema estrito, origem upstream fixa, SHA
completo do commit, sequência de release, hashes SHA-256 de setup.sh e run.sh,
perfil compatível e lista de pacotes restrita ao perfil compilado no launcher.
Não há campos que determinem comandos administrativos, caminhos livres,
origem alternativa ou etapas arbitrárias de shell.

revision deve aumentar quando qualquer conteúdo mudar. sequence identifica uma
versão aprovada e não pode ser reutilizada para outro commit na sequência mais
alta já vista pelo cliente. Commits e sequências duplicados no documento são
recusados. A versão oferecida é a de maior sequência, sem consultar a branch
principal para decidir qual código executar.

issued_at/expires_at usam segundos Unix UTC; a validade máxima é de 31 dias.
Há tolerância de até cinco minutos para emissão futura. Manifestos expirados,
revisões antigas, redução de sequência e alteração de conteúdo sob a mesma
revisão são recusados. O maior número de revisão, sequência, commit e digest
aceitos persistem mesmo depois de rollback.

O transporte usa curl sem .curlrc, apenas HTTPS, redirecionamentos limitados,
limites de tamanho e tempo, com verificação TLS. Falha de download ou assinatura
não ativa a versão candidata. A proteção local contra repetição depende da
preservação do estado e de um relógio correto; não é um sistema TUF completo.

## Comandos disponíveis

Use sempre uma raiz de instalação gerenciada pelo novo launcher, separada do
projeto e da instalação funcional de referência. Exemplo, depois de definir uma URL
e uma chave pública verdadeiras:

```bash
BIN="$HOME/Área de trabalho/laucher-xmen/target/release/victory-xmem-launcher"
INSTALL="$HOME/.local/share/victory-xmem-launcher"

"$BIN" --status "$INSTALL"
"$BIN" --configure-updates "$INSTALL" "$MANIFEST_URL" "$PUBLIC_KEY_HEX"
"$BIN" --check-update "$INSTALL"
"$BIN" --update "$INSTALL"
"$BIN" --rollback "$INSTALL"
```

MANIFEST_URL e PUBLIC_KEY_HEX são dados ainda não definidos pelo usuário;
o exemplo não deve ser executado com valores inventados. Nenhum comando de
atualização é iniciado automaticamente ao abrir o binário. A opção
--allow-system-packages só é necessária se houver dependências ausentes, além
da autorização Polkit do DNF. Uma consulta não instala pacotes nem prepara código.

--version informa a versão do launcher e seu commit inicial aprovado.
--status informa o ponteiro da versão ativa/anterior e a revisão aceita, sem
substituir a validação completa realizada antes de executar.

Trocas de chave ou URL não são aceitas silenciosamente pelo comando de
configuração. Rotação de chaves e recuperação após perda da confiança exigem
procedimento explícito posterior; não há uma chave de teste embutida.

## Preparação e ativação

O bloqueio install.lock é compartilhado por instalação, seleção, preparação,
jogo, atualização e rollback. A atualização e o rollback também recusam scopes
um-*.scope ativos. Executam como usuário comum. A consulta e a atualização
ocorrem somente por chamada explícita, sem serviços ou verificações durante jogo.

O cache Git bare INSTALACAO/source.git é semeado pelos objetos do checkout ativo.
Busca apenas o SHA aprovado necessário e mantém referências para os commits
obtidos. Worktrees separados em versions/COMMIT compartilham esses objetos;
não se clona uma cópia completa do repositório para cada atualização. Checkouts
com alterações rastreadas ou origem divergente são preservados com erro.
O cache não é apagado ou podado automaticamente, pois seus worktrees dependem dele.

A atualização revalida pacotes existentes e permite instalar somente nomes do
perfil local autorizado. O adaptador suportado é fedora45-v1: toolchains,
Proton, argumentos, artefatos, formato de dados e validações já auditados.
Um commit que mude esse contrato ou precise de dependências fora do perfil
requer adaptação explícita do launcher. Aprovar um commit compatível não requer
recompilar o launcher. Cabe ao mantenedor testar essa compatibilidade antes de assinar.

O candidato recebe somente configurações simples reconhecidas pelo seu
run.conf.default. GAME é recomposto na execução a partir do TOML compartilhado;
texto shell não suportado causa falha antes de executar setup. A origem fica
intacta. As etapas do setup original são fixas e reutilizam o backend de
instalação: sdk, dlls, mesa, vkd3d, wine, prefix, victory, fsr4 e win11.
O prefixo, os artefatos e os caches do candidato são próprios desse checkout;
o runtime Proton e as toolchains privadas compatíveis são reutilizados.

.launcher-preparation.toml registra a etapa e ready=false antes da preparação.
Somente a validação final dos scripts, Git, DLLs e Windows 11 permite ready=true.
Um candidato interrompido não é selecionado pelo jogo. Em nova tentativa,
os scripts reaproveitam o que suas verificações considerarem válido.
Uma versão pronta anteriormente é revalidada antes de ser reutilizada.

O arquivo version-state.toml guarda current e previous em uma única gravação
atômica com sincronização. Os arquivos de aprovação assinados, identificados
pelo SHA-256, já estão persistidos antes de o estado referenciá-los. Uma falha
na preparação mantém os ponteiros anteriores; uma interrupção antes da troca
deixa a versão antiga ativa. Como no armazenamento da Fase 1, uma falha de fsync
do diretório pode acontecer depois de rename: consulte --status após erro de disco.
Se o log falhar após uma ativação confirmada, a mensagem informa que a versão
já está ativa. Não há tentativa de desfazer automaticamente uma ativação válida.

## Dados, configurações e rollback

INSTALACAO/data e config.toml continuam compartilhados entre as versões;
nenhum desses arquivos é copiado, apagado ou sobrescrito pela atualização ou
rollback. O mecanismo não importa saves da instalação de referência.

As configurações simples do F1 são copiadas ao preparar uma versão nova;
no rollback, cada checkout conserva seu próprio run.conf. Configurações de F1
feitas na versão nova continuam nessa versão, e a anterior recupera seu próprio
arquivo. As preferências do launcher em TOML permanecem compartilhadas.

Rollback valida a versão anterior e sua aprovação local, troca os ponteiros e
não consulta a rede nem exige que a versão atual danificada esteja funcional.
As assinaturas dos manifestos locais de versões já instaladas são verificadas,
mas sua expiração não bloqueia jogar ou restaurar offline. A validade temporal
é obrigatória para aceitar uma consulta/atualização remota nova.

Rollback altera os binários selecionados; não retorna o progresso do jogo a
um save antigo. Não se promete reversão de formatos de save incompatíveis:
essa compatibilidade integra o perfil que o mantenedor precisa aprovar.
Pacotes de sistema eventualmente alterados pelo DNF também não são revertidos.

A instalação inicial da Fase 2 é reconhecida sem escrever ou migrar arquivos
automaticamente. Seu registro ready=true continua obrigatório. O instalador
inicial recusa reinstalar por cima de um histórico de atualizações/rollback.
A instalação funcional de referência continua bloqueada como destino gerenciado.

## Logs

logs/updates.log registra horários Unix UTC, revisão/digest aceitos, pedidos de
atualização/rollback, etapas do candidato e commit ativado. Saída e erros dos
programas externos ficam no mesmo log, com seus códigos propagados pelo backend.
O arquivo é privado (0600), com geração anterior de rotação em 8 MiB na fronteira
das operações. Um único subprocesso de compilação pode ultrapassar esse tamanho,
assim como no instalador da Fase 2. Logs de jogo registram o commit efetivamente ativo.

## Arquivos e dependências

Criados: src/models/updates.rs, src/services/signatures.rs, src/core/versions.rs,
src/core/updates.rs, src/test_support.rs, config/manifest.example.toml e este documento.

Modificados: src/main.rs, src/lib.rs, módulos de exportação, core/execution.rs,
core/installation.rs, services/git.rs, downloads.rs, storage.rs, session.rs,
dnf.rs, README.md e documentação das fases anteriores. O teste auxiliar só é
compilado sob cfg(test). Não foi acrescentada biblioteca Rust; Cargo.lock permanece igual.

OpenSSL foi adicionado à verificação/allowlist básica para Ed25519. Já existe
neste Fedora: openssl-4.0.3-1.fc45.x86_64. Nenhum pacote foi instalado ou atualizado.
Não foi criada implementação própria de criptografia. Todo código próprio de
produção e testes permanece Rust; Bash é usado apenas pelos scripts originais
quando uma operação real for solicitada e no teste anterior de escape.

## Testes e evidências

A suíte offline possui 41 testes aprovados. Onze foram acrescentados nesta fase:
assinatura real OpenSSL, adulteração, chave incorreta, limites de arquivo,
política do manifesto, expiração/repetição, cache assinado, rejeição sem mudar
estado, confiança desativada, bloqueio de operações, migração de configurações,
transação/rollback e candidatos incompletos. Alguns cenários são reunidos em um teste.
O Git local real demonstra dois worktrees compartilhando objetos, preservação
do checkout antigo e recusa de alterações locais/origem incorreta.

Um teste HTTPS adicional foi executado explicitamente: baixou um arquivo público
do commit aprovado apenas como dados, verificou seu SHA-256 e confirmou recusa
quando o limite foi reduzido a 64 bytes. Não executou o arquivo baixado.
Resultado: 42 testes distintos aprovados na validação desta fase. O teste de
rede antigo da Fase 2 não foi repetido. Ambos os testes de rede permanecem
ignorados por padrão para que cargo test funcione offline.

Comandos de qualidade: cargo fmt --check, cargo check --locked,
cargo clippy --all-targets --locked -- -D warnings, cargo test --locked e
cargo build --release --locked. Teste de transporte explícito:

```text
cargo test --lib --locked services::downloads::tests::real_https_transport_respects_size_limits -- --ignored --nocapture
```

Os testes de estado/candidato utilizam arquivos temporários e metadados de teste;
não certificam a preparação completa de um runtime nem a compatibilidade do jogo.
As chaves privadas geradas nos testes são descartáveis e removidas com os seus
diretórios temporários; não são incluídas no projeto nem usadas como confiança real.

## Problemas identificados, limites e riscos restantes

Não há repositório/chave de produção definidos nem outra versão real aprovada;
a consulta remota fica desativada conforme solicitado. Permanecem pendentes a
publicação do manifesto, instalação integral em Fedora limpo, atualização e
rollback reais com Wine, preservação prática dos saves e benchmarks de gameplay.
Não foi iniciado jogo ou setup nesta fase. O HEAD e os arquivos rastreados da
referência permaneceram iguais; run.conf.backup continua como arquivo preexistente.

A preparação de cada runtime isolado pode consumir bastante disco e recompilar
dependências; a reutilização incremental implementada é dos objetos Git do xmem.
Checkouts antigos, provas assinadas e objetos não são removidos automaticamente.
A assinatura autentica a aprovação do mantenedor, mas não substitui sua auditoria
do commit e dos downloads transitivos do setup original. Não se promete proteção
contra outro processo malicioso com o mesmo UID alterando arquivos privados.
Não há rotação remota de chaves nem recuperação automática de estado local perdido.

Próxima fase: interface Iced, integração dos botões, logs, estados de baixo consumo
e apoio ao projeto. Requer autorização explícita conforme o documento original.
