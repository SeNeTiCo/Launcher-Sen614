# Patch temporário: ambiente funcional existente

Ativado por core::reference::ENABLED = true. Jogar e Preparar usam o run.sh do
checkout funcional em ~/.local/share/LauncherDoRafa/xmem, validando commit,
origem, arquivos rastreados, DLLs e Windows 11 antes de executar.

O patch não reescreve run.conf da referência. A pasta selecionada deve coincidir
com o GAME já configurado. Os parâmetros gráficos aprovados são argumentos do
run.sh. Não se sobrepõem VICTORY_DATA_DIR, PROTON ou WINEPREFIX: saves, runtime
e caches seguem os caminhos originais. Durante gameplay, os scripts originais
continuam produzindo seus logs/caches/saves normalmente, inclusive o menu F1.

Instalar e atualizar ficam bloqueados na interface neste modo temporário.
A configuração própria do launcher e os logs adicionais continuam na raiz
própria. As dependências privadas incompletas dessa raiz não são utilizadas.

O usuário não autorizou excluir arquivos fora do projeto. Portanto a cópia
incompleta em ~/.local/share/victory-xmem-launcher foi preservada. Não existem
cópias desse ambiente dentro da pasta do projeto para apagar; target contém
somente artefatos de compilação do próprio launcher.

--validate-existing verifica o ambiente por leitura, sem iniciar o jogo.
O patch não importa saves, não instala pacotes e não inicia jogo nos testes.
