# Manutenção do port

A tela mostra Instalar enquanto o executável do port selecionado estiver ausente.
Com o executável presente, mostra Reinstalar e Desinstalar. A seleção considera
tanto a instalação própria quanto a pasta funcional escolhida pelo usuário.

Desinstalar solicita confirmação pelo kdialog e remove exclusivamente
`target/x86_64-pc-windows-msvc/release/victory.exe` do port selecionado.
O código-fonte e os caches permanecem para permitir a reinstalação sem refazer
dependências. Não remove deps, prefixo, runtime, toolchains, pacotes RPM, extras,
configurações, arquivos do jogo ou saves.

Reinstalar executa somente build.sh, com Cargo offline e instalação automática
do Rust desabilitada. Não chama setup.sh nem o gerenciador de pacotes.
O executável anterior fica preservado até a reconstrução e a validação
terminarem; em caso de erro, é restaurado. Se faltar uma dependência, a operação
informa o erro, sem tentar instalar pacotes. Instalar, quando os arquivos de
compilação continuam presentes após desinstalar, também usa esse caminho.

As operações exigem código com origem e commit esperados, recusam alterações
locais rastreadas, links no caminho do executável e sessões xmem ativas.
O launcher mantém o bloqueio de instalação durante a operação.

Validação de desenvolvimento: testes locais da biblioteca e compilação release.
Não se desinstala nem reinstala o port funcional automaticamente durante a
validação; essas operações dependem do clique explícito do usuário.
