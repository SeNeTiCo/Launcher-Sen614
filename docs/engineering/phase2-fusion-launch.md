# Fase 2 — Decisão de lançamento do Fusion

Data: 2026-12-24

## Objetivo

Definir como o Hermes abre o Fusion em processo separado, sem transformar o
Fusion em um app independente com atalho próprio e sem permitir que o
fechamento/crash do Hermes derrube o Fusion.

## Opções avaliadas

1. **Processo filho direto** (`/app/bin/sen614-fusion` ou binário irmão):
   simples e funciona bem fora do Flatpak, mas dentro do Flatpak o processo
   filho herda o sandbox e o ciclo de vida da instância do Hermes. Fechar o
   Hermes ou o encerramento do sandbox pode encerrar o Fusion junto.
2. **Nova instância Flatpak iniciada pelo host**
   (`flatpak-spawn --host /usr/bin/flatpak run --command=sen614-fusion io.github.senetico.Sen614`):
   cria uma instância separada do mesmo pacote/app-id, com sandbox e ciclo de
   vida próprios. Usa a permissão já existente `org.freedesktop.Flatpak` e
   mantém o mesmo app-id, desktop entry único e updater único.

## Decisão

- **Fora do Flatpak (desenvolvimento):** Hermes executa o binário irmão
  `sen614-fusion` no mesmo diretório do executável atual.
- **Dentro do Flatpak:** Hermes inicia uma instância separada via
  `flatpak-spawn --host /usr/bin/flatpak run --command=sen614-fusion io.github.senetico.Sen614`.

O Fusion não ganha `.desktop` nem atalho próprio. O botão “Ports
experimentais” do Hermes mostra confirmação e dispara esse comando.

## Consequências

- O binário `sen614-fusion` precisa ser instalado em `/app/bin/sen614-fusion`
  no Flatpak final (Fase 7). Nesta fase o manifesto continua só com o Hermes.
- Em desenvolvimento é necessário compilar o workspace (`cargo build
  --workspace`) para existir o binário irmão.
- Se o comando de lançamento falhar, o Hermes mostra o erro no status; não há
  fallback silencioso para processo filho dentro do Flatpak, para evitar um
  Fusion órfão preso ao sandbox do Hermes.
- O teste real dentro de um Flatpak instalado fica pendente para a Fase 7;
  nesta fase foram validados os comandos gerados (modo local e modo Flatpak) e
  o comportamento do binário Fusion isolado (`--version` e `--data-dir`).
