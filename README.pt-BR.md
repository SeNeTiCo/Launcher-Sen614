# Sen614 0.9.0 "Hermes" / Super Saiyajin 2

[English](README.md) | **Português (Brasil)**

> [!IMPORTANT]
> **Aviso sobre o suporte ao Fedora:** O suporte oficial ao **Fedora** está sendo descontinuado. Por divergir do padrão adotado pela maioria das distribuições Linux e impor exigências próprias muito rígidas do sistema, desenvolver, empacotar e manter compatibilidade especificamente para o Fedora tornou-se desproporcionalmente complexo.
>
> Caso novas versões sejam lançadas no futuro, o foco será **Linux Mint** e **distribuições baseadas em Debian (`.deb`)**. Ressaltamos que uma atualização para Linux Mint / Debian não é garantida, embora continue sendo uma possibilidade.

Launcher para instalar, atualizar e jogar ports no Linux com interface em português ou inglês. Reúne o **Hermes** (gerenciador principal e instalador do PengVIn) e o **Super Saiyajin 2 (Fusion)** (para jogar o `larp-more-better`).

[Downloads](https://github.com/SeNeTiCo/launcher-Sen614/releases) · [Apoie no Ko-fi](https://ko-fi.com/senetico) · [Notas da versão](docs/releases/0.9.0.md)

> **Aviso legal:** O Sen614 não incentiva, apoia nem facilita a pirataria.
> Para usar o launcher, você precisa possuir uma **cópia/licença legítima do jogo**
> — o próprio aplicativo solicita que você confirme isso antes de validar a pasta
> do jogo. O Sen614 não baixa, hospeda, distribui nem inclui arquivos de jogos,
> chaves criptográficas ou firmwares de consoles.

## Demonstração

[![▶ Veja o Sen614 em ação](https://img.youtube.com/vi/exh24Iy06N4/maxresdefault.jpg)](https://youtu.be/exh24Iy06N4)

> [!NOTE]
> - **Sobre o vídeo:** Esta gravação mostra a versão anterior (**0.5.0**). A versão **0.9.0** foi testada normalmente antes da publicação, mas um problema no próprio sistema Fedora durante o desligamento (sem relação com o launcher) corrompeu o ambiente de testes e impediu a gravação de um novo vídeo.
> - **Disponibilidade das fontes:** Por ser um projeto independente e sem fins lucrativos, o Sen614 não hospeda cópias próprias dos ports — instalações e atualizações dependem diretamente dos servidores de origem. Por isso, o **`larp-more-better`** pode deixar de estar disponível no futuro caso a origem saia do ar, enquanto o **PengVIn** tende a permanecer acessível por mais tempo por utilizar a rede distribuída **Radicle** combinada ao fallback verificado via **HTTPS**.

## O que você pode fazer

- Instalar dependências e o **PengVIn** pelo **Hermes**.
- Instalar, atualizar e voltar à versão anterior do **`larp-more-better`** pelo **Super Saiyajin 2**.
- Usar interface em **Português** ou **English** nos dois aplicativos.
- Escolher pasta de saves, perfil do console (**Series X** ou **Series S**) e opção de pular a abertura.
- Usar uma instalação manual existente do `larp-more-better` com validação automática.

## Requisitos

- **Linux `x86_64`** com **Flatpak** instalado (testado no **Fedora KDE 45**; a instalação de dependências também foi preparada para **Debian/Ubuntu**, **Arch** e **openSUSE**, mas, por não ter sido testada diretamente nessas distribuições, não é possível garantir total compatibilidade).
- **GPU AMD** (suporte experimental para **NVIDIA** no `larp-more-better`).
- Acesso à internet para baixar dependências e atualizações.
- Uma cópia legal do jogo fornecida por você.

## Baixar e instalar

1. Na página de [Releases](https://github.com/SeNeTiCo/launcher-Sen614/releases), baixe o arquivo **`Sen614.flatpak`**.
2. Dê **dois cliques** no arquivo baixado para abrir no **Discover** (se não abrir, use **Abrir com → Discover**).
3. Clique em **Instalar**. Se pedir para instalar o runtime ou habilitar o Flathub, aceite.
4. Abra o **Hermes** ou o **Super Saiyajin 2** pelo menu de aplicativos.

## Primeiros passos

1. Abra o **Hermes** se quiser instalar o **PengVIn** (ou abra direto o **Super Saiyajin 2**).
2. No **Super Saiyajin 2**, instale o **`larp-more-better`** pelo launcher (ou selecione uma instalação existente).
3. Selecione a pasta do seu backup legal do jogo e **confirme que você possui uma licença/cópia legítima**.
4. Opcionalmente, escolha sua pasta de saves e o perfil do console (**Series X** ou **Series S**).
5. Clique em **Jogar**.

## Bom saber

- Os ajustes gráficos ficam no menu do próprio port.
- Atualizações do `larp-more-better` podem ser verificadas na tela principal; se algo der errado, você pode voltar à versão anterior.
- Discos externos ou criptografados precisam estar montados e desbloqueados antes de selecionar a pasta do jogo.
- O controle funciona na interface do launcher apenas quando a janela está em foco.
- O jogo não é incluído no download.

## Apoie o desenvolvimento

Gostou do Sen614? Você pode apoiar o projeto pelo [Ko-fi](https://ko-fi.com/senetico). Toda contribuição é voluntária.

## Avisos e licença

O Sen614 é um projeto independente, sem vínculo com fabricantes de hardware, publicadoras de jogos ou mantenedores dos ports.

O código próprio do Sen614 não implementa obtenção de chaves, descriptografia de jogos nem quebra de DRM. Os arquivos originais do jogo são acessados somente para leitura durante a execução.

Ports e atualizações executam código externo com as permissões do usuário; o launcher não oferece isolamento completo da conta.

Consulte os [Termos de Uso](TERMS_OF_USE.md), o [Aviso Legal](DISCLAIMER.md) e a [Revisão de Segurança](docs/SECURITY-REVIEW.md).

O código original do Sen614 está sob a [Apache License 2.0](LICENSE). Componentes de terceiros mantêm suas próprias licenças — consulte o [NOTICE](NOTICE) e as [licenças de terceiros](THIRD_PARTY_LICENSES.txt).

Compilação e detalhes técnicos: [docs/BUILDING.md](docs/BUILDING.md)
