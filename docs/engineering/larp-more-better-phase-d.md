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

- `cargo test --workspace --locked`: **128 passed, 0 failed, 1 ignored**
- `cargo clippy --workspace --locked --all-targets -- -D warnings`: limpo
- `cargo fmt --all -- --check`: limpo
- Release e devtools compilados

## Pendência manual

- Teste visual/interativo do usuário e execução real do jogo pela nova capa
  do Fusion.
