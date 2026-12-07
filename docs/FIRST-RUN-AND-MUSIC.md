# Primeira instalação e áudio

A tela inicial contém apenas a capa do port disponível e Instalar, além do
controle de som. Durante a operação mostra o estado e eventuais erros.
O botão usa o instalador real existente. Autoriza a instalação dos pacotes
ausentes; a autenticação de administrador continua a cargo do Fedora.

Instalações existentes entram na interface normal. A preferência
initial_setup_complete é compatível com configurações antigas e é registrada
após a instalação inicial concluir. O histórico de versões também evita que
desinstalar somente o port apresente a primeira execução novamente.
Reinstalação e desinstalação do port mantêm o fluxo anterior.

A música fornecida pelo usuário é incorporada ao executável, extraída para um
arquivo temporário privado (0600) e reproduzida pelo ffplay já disponível no
sistema. Se ffplay estiver ausente, o launcher continua funcionando sem som;
nenhum pacote é instalado automaticamente para áudio. O controle de alto-falante
fica no canto inferior esquerdo nas duas telas. O áudio pausa quando Jogar é
acionado e retorna após o encerramento, respeitando o estado silenciado.
O processo e o arquivo temporário são limpos ao fechar normalmente o launcher.

Não foram importados controles, cenários ou operações fictícias da demonstração.
Os testes locais exercitam a escolha da tela e o tratamento de falha da instalação
em pastas temporárias. Não executam instalação de pacotes nem iniciam o jogo.
