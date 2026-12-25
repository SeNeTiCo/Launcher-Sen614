# Sen614 0.9.0 "Hermes" / Super Saiyajin 2

[English](README.md) | **Português (Brasil)**

Sen614 é um launcher para rodar ports de jogos no Fedora Linux com GPU AMD.
Ele reúne o **Hermes**, aplicativo principal, e o **Super Saiyajin 2**, que
executa ports antigos e adaptados.

> **Aviso legal:** O Sen614 não incentiva, apoia ou facilita a pirataria.
> Para usar o aplicativo e executar qualquer port, você precisa ter obtido
> uma cópia legal do jogo e ter o direito de usá-la neste computador.
> O Sen614 não baixa, hospeda, distribui nem inclui arquivos de jogos,
> chaves de jogos ou firmwares de consoles.

## O que tem nesta versão

- Hermes para instalar dependências e o PengVIn.
- Super Saiyajin 2 com três ports: **Xmem**, **larp-xmem** e **larp-more-better**.
- Interface em Português e English também no Super Saiyajin 2.
- Confirmação de cópia legal ao validar a pasta do jogo.
- Escolha de pasta de saves e perfil do console (Series X ou Series S).
- Instalação manual validada e restauração de versão anterior do larp-more-better v0.8.1.

## Requisitos

- Fedora Linux `x86_64` com GPU AMD.
- Flatpak instalado.
- Acesso à internet para baixar o runtime e dependências quando necessário.
- Uma cópia legal do jogo fornecida por você.

Outras distribuições ainda não têm execução validada para o jogo.

## Baixar e abrir

1. Na página de Releases, baixe o arquivo **`Sen614.flatpak`**.
2. Dê **dois cliques** no arquivo baixado. O Discover abrirá a instalação.
3. Clique em **Instalar**. Se ele pedir para instalar o runtime ou habilitar o
   Flathub, aceite.
4. Abra o **Hermes** ou o **Super Saiyajin 2** pelo menu de aplicativos.

Se o arquivo não abrir no Discover, use **Abrir com → Discover**. O comando
de terminal alternativo está em [docs/BUILDING.md](docs/BUILDING.md).

## Primeiros passos

1. Abra o **Hermes** e instale o PengVIn, se quiser usá-lo.
2. Abra o **Super Saiyajin 2** pelo menu de aplicativos.
3. Instale ou adote o **Xmem** primeiro. Os ports atuais do Super Saiyajin 2
   usam a base do Xmem.
4. Em **Configurações**, selecione a pasta do jogo e confirme que você tem
   uma cópia legal do jogo.
5. Escolha o port: **Xmem**, **larp-xmem** ou **larp-more-better**.
6. Opcionalmente, configure a pasta de saves e o perfil do console.
7. Clique em **Jogar**.

## Importante saber

- **Xmem** e **larp-xmem** estão marcados como **Abandonado** e não recebem
  mais atualizações.
- **larp-more-better** usa a versão fixa **v0.8.1**. Ainda não há atualização
  online automática; é possível restaurar a versão anterior quando disponível.
- Cada port mantém saves separados por padrão. Saves existentes podem ser
  selecionados manualmente; não há migração automática.
- O ajuste de gráficos fica no menu do próprio port.
- Discos externos ou criptografados precisam estar montados e desbloqueados.
- O controle funciona apenas quando a janela do launcher está em foco.
- O jogo não é incluído no download.

## Se precisar de ajuda

- No Super Saiyajin 2, use **Mostrar log** para ver status e erros.
- No Hermes, use **Copiar log** para levar o log para a área de transferência.
- Os logs ficam em `~/.local/share/sen614/logs/` e
  `~/.local/share/sen614-fusion/logs/`.
- Não compartilhe saves nem logs que possam conter dados pessoais.

## Avisos e licença

O Sen614 é um projeto independente e não possui vínculo com fabricantes de
hardware, publicadoras de jogos ou mantenedores dos ports.

Ports e atualizações executam código externo com as permissões do usuário.
O launcher não oferece isolamento completo da conta.

Consulte os [Termos de Uso](TERMS_OF_USE.md), o [Aviso Legal](DISCLAIMER.md)
e a [Revisão de Segurança](docs/SECURITY-REVIEW.md).

O código original do Sen614 está sob a [Apache License 2.0](LICENSE).
Componentes de terceiros mantêm suas próprias licenças. Consulte o
[NOTICE](NOTICE) e as [licenças de terceiros](THIRD_PARTY_LICENSES.txt).

Desenvolvimento e compilação: [docs/BUILDING.md](docs/BUILDING.md)
