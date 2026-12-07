# Configurações e perfis por port

## Interface

O bloco Preferências e registros com o caminho foi removido da tela principal.
Cada cartão de port contém Configurar este port. A área Geração de quadros foi
substituída por Configurações, com resumo do preset/ajustes e botão para a mesma
aba. A geração de quadros continua disponível dentro das configurações.

As entradas são distintas: Configurar este port abre somente a seleção da
instalação manual, com escolha de pasta que contém run.sh e validação antes de
salvar. Ajustar configurações abre presets Mínimo/Médio/Alto, opções manuais e
biblioteca de perfis com criação, atualização, renomeação e exclusão. Excluir requer um segundo clique explícito. Os controles
ficam bloqueados durante uma operação. O único port atualmente implementado
continua VIctory-xmem; não foram inventados cartões para ports inexistentes.

## Fonte dos parâmetros

Mínimo corresponde ao preset potato do upstream, Médio a medium e Alto a high.
Os valores foram copiados do commit funcional aprovado, e não de uma branch
mutável. Configurações individuais válidas substituem valores do preset nos
argumentos estruturados do run.sh. O usuário continua usando o mesmo executável
aprovado; mudar opções não atualiza o código do xmem.

Fonte: https://github.com/lobomfz/VIctory-xmem
Dados e atribuição em config/xmem/README.md. A lista de opções é construída a
partir do run.conf.default e reutilizada em memória. Campos experimentais são
omitidos, assim como caminhos de dados, binários e comandos livres. Valores
fora do catálogo são recusados antes de salvar/executar.

Os presets definem qualidade, sem prometer FPS. Para preservar a configuração
anterior, arquivos antigos mantêm os padrões já usados. Escolher explicitamente
um preset limpa overrides e desliga geração de quadros; esta pode ser escolhida
novamente. Padrão do port em um controle manual envia valor vazio para retornar
ao comportamento padrão do jogo naquela opção, inclusive quando o preset a
substituiria. Não é necessário editar arquivos shell manualmente.

O adaptador impede Series S com geração de quadros, FSR 4 ou resolução acima de
1920x1080. Selecionar Series S ajusta essas opções para valores compatíveis.
ML continua dependente do hardware/runtime; o xmem pode aplicar seu fallback.
Não houve validação nova de gameplay ou benchmark.

## Perfis compartilhados e propriedade

A biblioteca fica em profiles.toml, na raiz própria de preferências do launcher,
com gravação atômica privada (0600). Perfis têm identificador estável, nome,
port de origem e dados gráficos. Não contêm diretório do jogo, saves, prefixo,
instalação local, comandos administrativos ou credenciais.

A lista não filtra o port de origem: perfis de outros ports podem ser escolhidos.
Os adapters de outros ports podem usar compatible_arguments com sua allowlist;
campos sem suporte não são enviados ao processo. O contrato está preparado e
foi testado com outro identificador de port; outros backends reais ainda precisam
de seus respectivos adapters quando forem integrados.

Editar configurações na tela não sobrescreve o perfil salvo. Selecionar um
perfil carrega uma cópia, e Salvar novo cria um novo perfil com o port atual
como origem. Atualizar/renomear/excluir exigem o port de origem tanto na interface
quanto na API de armazenamento. Um perfil de outro port aparece somente leitura.
O identificador selecionado e os valores efetivos são persistidos em config.toml.

A transação segura o bloqueio profiles.lock durante carregar, alterar e gravar,
evita perder alterações de outra instância e libera explicitamente o bloqueio
inclusive quando uma edição não autorizada é recusada. Limites: 128 perfis,
nomes com até 60 caracteres e biblioteca com até 256 KiB.

## Instalação e ambiente

Instalar permanece disponível na interface e continua usando o instalador do
launcher para baixar e preparar o commit aprovado. Esta implementação não
iniciou instalação ou jogo. Não houve exclusão de arquivos externos ao projeto.

Na tela Configurar este port, usar uma instalação existente é uma escolha explícita. Configurações
antigas do patch deste computador preservam a referência funcional; instalações
novas usam o ambiente gerenciado do launcher por padrão. Terminar uma instalação
nova não muda automaticamente a escolha do usuário. Para usar a cópia gerenciada,
é preciso desativar a opção de ambiente existente e aplicar.

O ambiente existente continua preservando seus próprios saves e prefixo; o
ambiente gerenciado usa seus próprios dados, como já fazia. Não há migração
silenciosa de saves entre ambientes. A rotina de cópia de logs passa a escolher
o arquivo correspondente à preferência de ambiente, mantendo essa funcionalidade.
Atualização/rollback seguem bloqueados quando se usa a referência funcional.

## Verificação

Testes cobrem presets e overrides nos argumentos, rejeição de opções inválidas,
limites Series S, seleção compatível por outro port, rejeição de atualização e
exclusão por port diferente, preservação do arquivo em erro, renomeação pelo
proprietário e persistência. A validação inclui a suíte existente, rustfmt,
cargo check, Clippy -D warnings e compilação release.

Resultado final: 52 testes locais passaram, dois testes de rede ignorados por
padrão; rustfmt, cargo check, Clippy -D warnings e build release aprovados.
O teste inicialmente detectou retenção transitória do lock após uma recusa;
foi corrigido com liberação explícita e a suíte passou depois da correção.
A tentativa de captura visual mostrou outra janela ativa, portanto não serve
como evidência visual desta aba. Não foi executado gameplay para validar os
parâmetros de cada preset nem uma instalação nova completa nesta atualização.

## Correção de organização solicitada pelo usuário

A instalação manual agora é selecionada em uma tela simples, em ui/port_setup.rs.
O caminho escolhido é persistido em existing_port_directory, sem modificar o
checkout selecionado durante a validação. O ambiente é validado pelo commit,
origem e artefatos aprovados. Instalar continua na tela principal para downloads
e instalação gerenciada. A pasta do port não é a pasta dos arquivos do jogo.

Os controles gráficos e de perfis ficam somente em Ajustar configurações. Essa
aba recebeu largura explícita, cartões com clipping e cabeçalho/rodapé fora da
rolagem, para conter a pintura dos controles na região correta. A correção de
layout deve ser conferida no desktop; a validação automatizada cobre navegação
e preservação das funções existentes, sem iniciar gameplay.

Verificação da correção: 53 testes locais aprovados e dois testes de rede
ignorados por padrão; rustfmt/check/Clippy/release aprovados.
