# Fase 3 — Decisão sobre jogos fora do `home` no Flatpak

Data: 2026-12-24

## Contexto

O manifesto Flatpak atual (`io.github.senetico.Sen614`) concede
`--filesystem=home` e `--talk-name=org.freedesktop.Flatpak`. Na instalação
legada detectada na Fase 0, a pasta do jogo está em um volume removível sob
`/run/media/...`, fora de `$HOME`.

## Opções avaliadas

1. **Não ampliar permissões; validar e operar caminhos externos pelo host**
   - O Fusion aceita o caminho digitado/colado e valida no host via
     `flatpak-spawn --host` (`test`, leitura de manifesto/executável, etc.).
   - O runtime do jogo e os scripts continuam rodando no host, com acesso ao
     caminho montado pelo usuário.
   - O sandbox do app não recebe acesso direto a `/run/media`, `/media` ou
     `/mnt`.
   - Limitação: um seletor de arquivos dentro do sandbox não enxerga esses
     volumes; o fluxo precisa usar caminho digitado/colado ou um portal.

2. **Adicionar permissões amplas ao manifesto**
   - Ex.: `--filesystem=/run/media`, `--filesystem=/media`,
     `--filesystem=/mnt`.
   - Permite ao app sandbox ler/escrever diretamente nesses locais, mas amplia
     a superfície de acesso do sandbox a todos os volumes montados.

3. **Portal FileChooser**
   - Mais seguro em tese, mas exige tratar o caminho exposto pelo portal e
     pode não corresponder diretamente ao caminho esperado pelos scripts do
     host; fica para avaliação futura.

## Decisão

Adotar a **opção 1 nesta entrega**:

- **Nenhuma permissão Flatpak nova será adicionada agora.**
- Caminhos de jogo/save fora do `home` serão validados por comandos no host,
  passando o caminho como argumento separado, sem interpolação de shell.
- O Fusion deve rejeitar caminhos com caracteres de controle, barra invertida
  ou inválidos para o mapeamento Wine, preservando as validações do v1.
- Qualquer necessidade futura de seletor visual para volumes externos deverá
  passar por autorização explícita para alterar o manifesto.

## Revisão de segurança

- O modelo atual já usa `flatpak-spawn --host` + `--filesystem=home`, portanto
  o sandbox é deliberadamente fraco para permitir ferramentas nativas do host.
- Não ampliar para `/run/media`, `/media` ou `/mnt` reduz a exposição dentro do
  sandbox.
- Caminhos fornecidos pelo usuário não podem ser concatenados em scripts;
  devem ser argumentos posicionais validados.
- A pasta do jogo continua montada como somente leitura no namespace de
  execução do port (contrato do v1).
- Volumes removíveis precisam estar montados/desbloqueados antes da seleção.
