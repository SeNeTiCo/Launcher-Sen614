# Revisão de segurança antes da publicação

Data: 11 de dezembro de 2026.

## Escopo e resultado

Revisão manual dos caminhos de instalação, atualização, execução, importação de
saves, extração de pacotes, exportação de diagnóstico e arquivos publicáveis.
Incluiu comparação do Cargo.lock com a base pública RustSec e identificação das
dependências efetivamente utilizadas pela compilação Linux com os recursos
atuais do Cargo.toml. Não foi uma auditoria independente dos ports, drivers,
Proton, kernel ou bibliotecas do sistema.

Não foram identificadas credenciais reais ou caminhos pessoais da máquina nos
arquivos selecionáveis para publicação. A ocorrência de um cabeçalho de chave
privada pertence a um teste com conteúdo fictício.

## Correções aplicadas

- O reforço adicional de privacidade do diagnóstico LarpCity foi revertido
  a pedido do usuário. A exportação voltou ao filtro anterior. A comparação
  com o log original identificou que o reconhecimento de caminhos sem aspas
  pode ocultar campos técnicos subsequentes; essa limitação já existia no
  filtro anterior e permanece pendente.
- O script do LarpCity fixa a busca de ferramentas em `/usr/bin:/bin` e usa o
  modo isolado do Python, evitando importar módulos indicados pelo ambiente.
- A seleção manual resolve também links simbólicos na subpasta `Larp`. Antes
  de iniciar, o launcher verifica a separação entre a instalação e o jogo e usa
  o caminho de save retornado pela validação atual.
- O `.gitignore` passou a cobrir os estados dos ports, runtime gráfico,
  atualizações, cache Git, backups, arquivos temporários e outros formatos de
  credenciais locais. Um AppImage antigo gerado foi removido; nenhum código,
  save ou instalação de port foi apagado.

## Dependências

Foram comparados os intervalos dos avisos RustSec correspondentes aos pacotes
do Cargo.lock. A comparação usou um script local de leitura da base oficial,
e não uma execução de `cargo audit`. O grafo Linux atual contém 258 pacotes,
incluindo o próprio launcher.

| Pacote | Resultado | Acompanhamento |
| --- | --- | --- |
| `lru 0.16.4` | Está no lockfile e tem aviso de segurança de memória; não aparece no grafo da compilação Linux atual. | Rever antes de ativar recursos opcionais que o utilizem; a correção publicada é `>=0.18.2`. |
| `paste 1.0.15` | Dependência transitiva com aviso de falta de manutenção. | Acompanhar substituição pelo upstream. |
| `rustybuzz 0.20.1` | Dependência transitiva com aviso de falta de manutenção. | Acompanhar substituição pelo upstream. |
| `ttf-parser 0.25.1` | Dependência transitiva com aviso de falta de manutenção. | Acompanhar substituição pelo upstream. |

O aviso de `lru` depende de condições específicas de destruição de chaves e
recuperação de panic, conforme
[RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html).
Os avisos de manutenção são
[RUSTSEC-2024-0436](https://rustsec.org/advisories/RUSTSEC-2024-0436.html),
[RUSTSEC-2026-0206](https://rustsec.org/advisories/RUSTSEC-2026-0206.html) e
[RUSTSEC-2026-0192](https://rustsec.org/advisories/RUSTSEC-2026-0192.html).
Não foram encontrados outros avisos aplicáveis às versões comparadas nessa
consulta. Isso não demonstra ausência de vulnerabilidades desconhecidas.

## Limites de confiança

- Atualizações de ports executam código dos respectivos projetos. HTTPS,
  origem fixa e hashes protegem transporte e integridade; não garantem que o
  conteúdo publicado pelo upstream seja seguro. Atualizações diretas não
  exigem aprovação criptográfica do mantenedor do Sen614.
- Scripts de preparação e atualização do Xmem executam com as permissões do
  usuário. A montagem de jogo somente para leitura não constitui isolamento
  completo da conta.
- O LarpCity usa bubblewrap, mas compartilha recursos necessários da sessão,
  incluindo o servidor X11/XWayland. Essa integração não oferece isolamento
  completo contra um aplicativo malicioso.
- Instalações manuais são código escolhido pelo usuário; a validação de
  estrutura não certifica sua procedência.
- O filtro de diagnóstico reduz exposição acidental, mas o texto exportado
  deve ser revisado antes de compartilhado. Logs brutos e saves permanecem
  locais e não devem ser enviados ao repositório.

## Validação

- A revisão inicial passou em 96 testes; três testes opcionais de rede/GPU
  ficaram ignorados. Após a reversão do reforço de privacidade, o teste
  específico desse reforço foi retirado junto com a alteração.
- Permanece o teste de resolução de links na seleção manual.
- Os testes de permissões foram executados no ambiente real do usuário. O
  isolamento da ferramenta apresenta `/` e `/tmp` com proprietário diferente
  de root e provoca recusas esperadas nas verificações de diretório seguro.
- A sintaxe do script foi verificada com `bash -n`; `git diff --check` passou.

Esta revisão não publica código nem cria uma release. O executável distribuído
deve ser recompilado a partir do conteúdo revisado.
