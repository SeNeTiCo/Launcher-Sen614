# larp-more-better no Fusion — Fase D: UI e integração

Data: 2026-12-24

## Entregue

- `larp-more-better` adicionado como terceiro port do seletor do Fusion:
  `Xmem`, `larp-xmem`, `larp-more-better`, com navegação por setas do
  teclado, controle e mouse e a mesma animação de troca de port.
- Tela central:
  - capa compartilhada;
  - nome e status (`Pronto`, `Não instalado`, `Xmem ausente`, `Trabalhando…`);
  - aviso de pasta do jogo quando necessário;
  - botão **Jogar (larp-more-better)** ou **Instalar larp-more-better**;
  - **sem cadeado “Abandonado”** nesse port;
  - **Configurar larp-more-better** e **Mostrar log**.
- Painel **Configurar larp-more-better**:
  - pasta de saves opcional + Salvar/Usar padrão;
  - perfil do console `Series X` / `Series S`;
  - **Opções avançadas**:
    - instalação manual validada da pasta oficial v0.8.1;
    - restaurar versão anterior quando disponível;
    - versão ativa/anterior, pacote, caminho do `lmb.toml` e logs.
- Painel **Mostrar log** com status e linhas de operação do port.
- Fluxo de instalação:
  - verifica dependências via catálogo do Fusion;
  - mostra modal de confirmação de pacotes/ferramentas;
  - confirma/cancela por mouse, teclado ou controle.
- Estado e eventos do port integrados ao loop do Fusion:
  - refresh ao trocar para o port, ao salvar Configurações e após operações;
  - erros abrem o log automaticamente;
  - troca de port e abertura de Configurações respeitam foco, bloqueios e
    confirmações.
- Texto de Configurações globais atualizado para citar `larp-more-better`.
- Testes de navegação atualizados para os três ports.

## Verificações

- `cargo test --workspace --locked`: **131 passed, 0 failed, 1 ignored**
- `cargo clippy --workspace --locked --all-targets -- -D warnings`: limpo
- `cargo fmt --all -- --check`: limpo
- Release e devtools compilados

## Pendência manual

- Teste visual/interativo do usuário e execução real do jogo pela nova capa
  do Fusion.

## Correção pós-teste manual

- A validação de saves agora aceita também a pasta `0009000000000001` e
  subpastas dela, normalizando para a raiz de dados que contém
  `<TITLE_ID>/saves/0009000000000001`. Antes, escolher
  `.../7952987A/saves/0009000000000001` era rejeitado e o `save_directory`
  não era gravado.
- Adicionado seletor nativo de pastas (**Escolher pasta…**) para saves do
  `larp-more-better`, instalação manual e saves do `larp-xmem`. Usa `kdialog`
  em Plasma/KDE e `zenity` nos demais ambientes, com fallback entre os dois;
  executa no host também dentro do Flatpak.
- A pasta escolhida é validada e salva automaticamente; o painel mostra a
  pasta de saves em uso, mensagens de status/erro e aceita `Enter` no campo.
- O campo de saves continua editável como alternativa manual.
- Adicionado modal de confirmação de cópia legal antes de validar/salvar a
  pasta global do jogo em Configurações; ao escolher “Não”, nada é salvo e o
  usuário pode tentar novamente.
