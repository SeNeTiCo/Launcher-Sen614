# Backend de instalação — Fase 2

## Caminhos e proteção da instalação de referência

O chamador fornece uma raiz absoluta dedicada. A raiz não pode conter "..",
atravessar links simbólicos nem coincidir com a instalação funcional de referência
ou seus ancestrais. Diretórios não vazios sem o marcador de gerenciamento são
recusados. O código não importa nem escreve na instalação funcional.

Dentro da raiz ficam downloads, runtimes, toolchains, logs, registro TOML
e versions/<commit>. O lock utiliza o mecanismo do sistema operacional e
permanece como arquivo; a liberação ocorre ao fechar o descritor, inclusive
após encerramento do processo. Não se remove o lock durante seu uso.

Não se promete proteção contra um processo malicioso do mesmo UID alterando
simultaneamente os diretórios privados.

## Dependências

config/fedora-packages.txt contém os 214 acréscimos históricos aprovados.
O programa também verifica curl, unzip, tar, xz, Python, pkg-config, systemd,
util-linux-core e Vulkan Loader de 64 bits, normalmente presentes na base.

A arquitetura i686 é verificada separadamente. A lista de argumentos de DNF
é limitada a esse perfil compilado no programa; não aceita opções arbitrárias.
Apenas o subprocesso /usr/bin/dnf5 é elevado por /usr/bin/pkexec. A lista de
ausentes é calculada antes e novamente verificada após a operação. O DNF resolve
as dependências e pode atualizar pacotes existentes. Não há promessa de instalar
exatamente 214 RPMs em toda máquina ou data.

Em seguida são verificadas as ferramentas e as 15 expressões pkg-config do
commit aprovado. Não há alterações em firmware, boot, partições ou kernel.

## Fontes e integridade

Git usa a origem fixa e o SHA completo aprovado, com prompt interativo e hooks
desabilitados. O fetch é restrito ao commit necessário. Na retomada, um HEAD
correto é reutilizado; alterações locais são preservadas com erro explícito.

GE-Proton11-16 é obtido do release original por HTTPS com SHA-512 fixado,
conferido contra o arquivo e checksum auditados. Redirecionamentos são limitados
a HTTPS e o curl verifica TLS. Arquivos só recebem seu nome final após hash
válido; arquivos finais válidos são reutilizados. Um download interrompido
reinicia a transferência, sem retomar bytes por HTTP Range.

O tar listado precisa conter somente caminhos relativos dentro da pasta esperada.
A extração tem marcador de conclusão vinculado ao hash; extrações incompletas
são repetidas. O arquivo só é extraído após verificação integral do SHA-512.

## Preparação

Rust privado usa CARGO_HOME e RUSTUP_HOME dedicados, sem modificar o PATH
persistente. O setup recebe explicitamente PROTON e as toolchains privadas.
O conjunto aprovado inclui Rust 1.98.1 para xmem, seu alvo Windows MSVC e
Rust 1.100.1 adicional. São mantidos rustfmt, Clippy e documentação.

Etapas originais: sdk, dlls, mesa, vkd3d, wine, prefix, victory, fsr4, win11.
Com Proton, o próprio setup pula a compilação do wineserver alternativo.
Não são executados shaders, warm nem play nesta fase.

O registro installation.toml é escrito antes das etapas com ready=false.
Somente a validação final grava ready=true. O registro não autoriza pular
etapas sozinho: uma nova tentativa revalida pacotes, hash do arquivo Proton,
checkout e artefatos. Os scripts originais reaproveitam seus caches e stamps.

A política de SDK/dependências transitivas do setup original ainda contém
fontes mutáveis. O SHA do xmem e o Cargo.lock não congelam todo o ecossistema
externo. Uma instalação completa em Fedora limpo continua pendente.

## Processos e logs

Programas recebem argumentos estruturados; não há shell concatenando entrada
do usuário. Bash é usado somente para o setup original no checkout aprovado.
Variáveis herdadas de outra sessão Wine/xmem e injeções de loader são removidas.

stdout e stderr são encaminhados a arquivo, sem acumular saída do setup na RAM.
Os logs são privados (0600) e giram entre duas gerações quando ultrapassam 8 MiB,
na fronteira entre subprocessos; um subprocesso individual pode ultrapassar esse
tamanho. O progresso indica a etapa real, sem porcentagens fabricadas.

## Validações e limites

Foram testados Git local e remoto reais, download HTTPS e hash, cache de download,
argumentos de processos, saída não zero, permissões, exclusão mútua e proteção de
diretórios existentes. O diagnóstico real não encontrou pacotes ausentes.

Não foram executados DNF com privilégio, rustup privado nem o setup completo.
A autorização Polkit e a instalação integral serão exercitadas em ambiente
isolado na fase de validação correspondente. Não há certificação de desempenho,
compatibilidade universal, atualização ou rollback nesta fase.

A Fase 4 reutiliza a preparação em checkouts isolados e acrescenta OpenSSL à
verificação básica. O histórico de versões impede reinstalação inicial indevida.
Veja [atualizações e rollback](UPDATES.md).
