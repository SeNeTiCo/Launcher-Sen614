# Refinamento visual da interface

A estrutura e a identidade atuais foram preservadas: Iced nativo, base escura,
roxo e verde-lima. Backend, parâmetros do jogo, patch de ambiente existente,
cópia/compactação de logs e comportamento dos lembretes não foram alterados.

A capa fornecida pelo usuário foi incorporada sem alteração em
assets/images/port-cover.png. O SHA-256 coincide com o anexo original. É a arte
compartilhada usada pela seleção de ports; o catálogo atualmente implementado
contém somente VIctory-xmem. A imagem é mostrada inteira, com proporção preservada,
sem recorte, e permanece embutida no executável para funcionar offline.

A seleção recebeu um cartão com capa vertical, identificação do port e estado
selecionado. O cabeçalho principal identifica o jogo e a biblioteca. Ações de
jogo, arquivos, preferências, geração de quadros, atualizações e atividade têm
hierarquia e espaçamento consistentes. A referência Steam serviu apenas para
organização de informação: não foram copiados layout, ícones ou identidade.

Os ícones em assets/icons são SVGs próprios, com grade 24 px, traços e cantos
consistentes. Handles de SVG e imagem são reutilizados por OnceLock, evitando
recarregar os assets a cada atualização da tela. Nenhuma dependência nova foi
acrescentada: image/svg já estavam habilitados no Cargo.toml recebido.

Arquivos alterados: src/ui.rs (somente registro do módulo de ícones),
src/ui/view.rs e src/ui/theme.rs. Novos: src/ui/icons.rs, assets/icons/*.svg,
assets/images/port-cover.png e esta documentação. Alterações anteriores de
outro agente em Cargo/logs/workers foram preservadas.

Verificações: cargo check, cargo fmt --check, Clippy com -D warnings e build
release passaram. A janela foi aberta no Fedora/Wayland com configurações
isoladas dentro do projeto e conferida por captura; nenhum jogo ou instalador
foi iniciado. A suíte existente passou: 47 testes locais aprovados e dois testes de rede
ignorados por padrão. Não há benchmark novo de gameplay.

