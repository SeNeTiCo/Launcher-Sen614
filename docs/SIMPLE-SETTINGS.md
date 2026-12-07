# Ajustes simplificados

A interface foi reescrita em Rust/Iced com os componentes e cores do próprio
projeto. As imagens do usuário serviram apenas como referência de organização;
nenhum código de outro launcher foi utilizado.

A tela sempre abre em Essenciais, com três cartões de preset (Mínimo/Médio/Alto)
e somente dez opções: console, resolução, tela cheia, FSR, geração de quadros,
ray tracing, vídeos, preparação de pipelines, RAM reservada e áudio. As opções
ficam em grupos Imagem e Execução, com explicações curtas. Não aparecem nomes de
variáveis de ambiente na primeira aba.

Avançado mantém as opções adicionais do catálogo validado, sem repetir os
controles essenciais. Meus perfis mantém seleção, criação, atualização e
exclusão, respeitando o port de origem. Os perfis existentes não são apagados
nem regravados ao trocar de aba. A seleção manual da instalação continua na
tela Configurar este port, separada dos ajustes.

Rótulos como 1080p, Qualidade, Equilibrado, Desempenho, Ligado e 8 GB são apenas
apresentação; Choice preserva separadamente o valor enviado ao backend. Opções
numéricas avançadas não são convertidas indevidamente em Ligado/Desligado.
O formulário básico oculta FSR/geração de quadros indisponíveis no Series S e
restringe sua resolução às opções já aceitas pelo adaptador.

A seleção de preset mantém a regra existente: redefine ajustes manuais e
desliga geração de quadros. Isso é informado na tela. Quadros podem ser ativados
novamente no controle correspondente quando o perfil de console permite.

Cabeçalho, abas e rodapé ficam fora da rolagem. O botão Salvar ajustes usa o
armazenamento já existente; não dispara instalações ou execução do jogo.
A lógica de parâmetros, presets oficiais, armazenamento e scripts não foi
substituída nesta atualização.

Arquivos alterados: src/ui.rs, src/ui/settings.rs e documentação. Sem novas
dependências. Os testes verificam que rótulos amigáveis mantêm os valores
originais e que reabrir os ajustes retorna à aba Essenciais. A suíte existente,
formatação, Clippy e build release são usados na verificação final. Nenhum jogo
ou instalador foi iniciado durante esta implementação.

Verificação final: 54 testes locais passaram, dois testes de rede ignorados
por padrão; rustfmt, cargo check, Clippy -D warnings e build release aprovados.
