# Sen614 0.9.0 "Hermes"

[English](README.md) | **Português (Brasil)**

**Sen614 0.9.0 "Hermes" e o Fusion "Super Saiyajin 2" para Fedora Linux com GPU AMD.**

Instale, abra e atualize seus ports em uma interface em português ou inglês. Use instalações e saves que você já tem e ajuste os gráficos pelo menu do próprio port.

[▶ Veja o Fusion em ação](https://youtu.be/exh24Iy06N4) · [Downloads](https://github.com/SeNeTiCo/launcher-Sen614/releases) · [Apoie no Ko-fi](https://ko-fi.com/senetico) · [Notas da versão](docs/releases/0.9.0.md)

## O que você pode fazer

- Gerenciar Xmem e LarpCity no mesmo aplicativo, com instalações, saves e logs separados por padrão.
- Instalar pelo launcher ou selecionar uma instalação compatível existente.
- Atualizar os ports e voltar à versão anterior nas instalações gerenciadas compatíveis.
- Escolher entre versões estáveis e de teste do LarpCity.
- Guardar uma combinação funcional dos componentes gráficos do LarpCity e restaurá-la depois.
- Exportar um diagnóstico para ajudar a investigar problemas.

O Sen614 utiliza componentes gráficos próprios do ambiente dos ports, sem substituir o driver Mesa do sistema.

**Mais constância nos quadros do LarpCity:** nos testes do desenvolvedor no Fedora KDE 45 com GPU AMD, reutilizar a base gráfica do Xmem pelo Fusion melhorou a regularidade dos quadros. Na percepção do desenvolvedor, a sensação ao jogar lembra a experiência no PS3.

Os resultados podem variar conforme o hardware, a cena e as configurações gráficas.

## Compatibilidade e consumo observado

O Sen614 é voltado para **Fedora Linux x86_64 com GPU AMD**. Você precisa fornecer sua própria cópia local do jogo, obtida legalmente.

O launcher apresenta um aviso em computadores com menos de **24 GiB de RAM**, mas não impede a execução. Esse valor é uma referência, não um requisito mínimo validado.

Estes foram os valores observados no teste do desenvolvedor:

| Item | Resultado do teste |
|---|---|
| **Sistema** | Fedora KDE 45 |
| **GPU** | AMD |
| **Configuração gráfica** | Preset Series X, qualidade alta |
| **Memória reportada (Commit)** | Aproximadamente **6,9 GB** |
| **VRAM** | Aproximadamente **10,6 GB** |

Esses valores representam o consumo observado durante o teste, não os requisitos mínimos de hardware.

O valor de Commit corresponde à leitura do monitor de desempenho e não representa necessariamente o consumo de RAM física. Considere também a memória utilizada pelo sistema operacional e por outros aplicativos.

### Ambiente de testes

- **Versão 0.0.1:** processo de instalação testado em um ambiente limpo do Fedora KDE 45, contendo apenas os aplicativos padrão do sistema, ChatGPT e OBS Studio.
- **Versão 0.9.0 "Hermes" / "Super Saiyajin 2":** inclui o Fusion integrado, tradução Português/English no Fusion, ícone do Sen614 e confirmação de cópia legal.

## Download e primeiros passos

**[Baixar Sen614 0.9.0 "Hermes"](https://github.com/SeNeTiCo/launcher-Sen614/releases)**

1. Na página de Releases, baixe o arquivo `Sen614.flatpak`.
2. Na pasta **Downloads**, abra o arquivo pelo Dolphin. Se ele pedir confirmação, escolha **Executar**.
3. Se faltar permissão para abrir o arquivo, clique nele com o botão direito, vá até **Propriedades → Permissões**, permita a execução e abra o arquivo novamente.

Execute o launcher como usuário comum, sem utilizar `sudo`.

### Dentro do launcher

1. Instale a base Xmem compatível pelo launcher, caso ainda não esteja instalada.
2. Escolha **Xmem** ou **LarpCity**.
3. Instale o port pelo aplicativo ou use **Configurar este port** para selecionar uma instalação existente.
4. Selecione a pasta do jogo e, opcionalmente, uma pasta de saves existente.
5. Autorize a instalação dos pacotes necessários quando solicitado.
6. Inicie o port e ajuste os gráficos pelo menu dele.

**Importante:** o Fusion utiliza a base gráfica do Xmem para executar o LarpCity. Por isso, é necessário instalar essa base antes de utilizar o LarpCity, mesmo que você já tenha o port instalado.

Caso ainda não tenha o LarpCity, o próprio Sen614 permite instalá-lo após a preparação da base Xmem.

## Antes de começar

- Instalações manuais do LarpCity são atualizadas fora do launcher. As funções de desinstalação e reinstalação do LarpCity ainda não estão disponíveis.
- Atualizações gerenciadas do LarpCity preservam a versão anterior e uma cópia de recuperação dos saves, quando presentes. Voltar à versão anterior não restaura os saves automaticamente.
- A compatibilidade com controles depende do port e dos componentes utilizados por ele.
- Computadores com várias GPUs podem precisar de ajustes adicionais.
- Discos externos ou criptografados devem estar montados e desbloqueados antes da seleção dos arquivos.

## Precisa de ajuda?

Exporte o diagnóstico pelo launcher e revise o arquivo antes de compartilhar.

Caso faltem informações, consulte o log local original. Não publique saves nem logs brutos que possam conter dados pessoais.

## Apoie o desenvolvimento

Gostou do Sen614? Você pode apoiar a continuidade do desenvolvimento pelo [Ko-fi](https://ko-fi.com/senetico).

Toda contribuição é voluntária.

<details>
<summary>Detalhes técnicos e compilação</summary>

### Abrir pelo terminal (opcional)

Na pasta do download, execute os comandos como usuário comum, sem `sudo`.

```bash
chmod +x ./Sen614-0.9.0-fedora-x86_64
./Sen614-0.9.0-fedora-x86_64
```

### Requisitos técnicos

- O launcher aceita Fedora `x86_64` e verifica a presença de uma GPU AMD.
- A CPU precisa oferecer `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `movbe`, `xsave`, `sse4_2`, `ssse3`, `popcnt` e `cx16`.
- O aviso abaixo de 24 GiB de RAM utiliza a máquina de referência como comparação e não bloqueia a execução.
- É necessária uma sessão de usuário `systemd` ativa. Pacotes ausentes são instalados pelo Polkit, mediante autorização.
- O LarpCity utiliza X11 ou XWayland, com `DISPLAY` e `XAUTHORITY` válidos. O script atual utiliza `/dev/dri/renderD128`.
- Instalações manuais do LarpCity precisam do pacote Linux FULL, incluindo `bin/larp.exe` e `bin/fsr`.
- O ambiente gerenciado utiliza GE-Proton e Mesa RADV privados. É possível restaurar seleções anteriores ou uma combinação marcada como funcional.
- O Fusion utiliza a base gráfica do Xmem para executar o LarpCity.
- Alguns componentes da base Xmem referenciam a revisão `6d35379e9622b490ffcd1ff6b77da212c4554aa5`. Uma revisão qualquer não garante uma base compatível.
- Os dados gerenciados do Hermes ficam em `~/.local/share/sen614` e os do Fusion em `~/.local/share/sen614-fusion`. Instalações legadas do Xmem em `~/.local/share/victory-xmem-launcher` continuam sendo adotadas.
- Integrações opcionais: `ffplay` para música, MangoHud nos caminhos compatíveis e `wl-copy` no Wayland.

### Compilação a partir do código-fonte

O Sen614 é desenvolvido em Rust com Iced.

Quem baixou `Sen614.flatpak` já possui o launcher pronto para abrir e não precisa realizar esta etapa.

Para compilar o Sen614 no Fedora, utilize o Rust **1.100.1**, especificado em `rust-toolchain.toml`, e execute o comando na pasta do projeto:

```bash
cargo build --release --locked --workspace
```

O build do workspace gera os executáveis `target/release/victory-xmem-launcher` (Hermes) e `target/release/sen614-fusion` (Fusion).

Para abrir o launcher compilado, execute como usuário comum:

```bash
./target/release/victory-xmem-launcher
./target/release/sen614-fusion
```

A preparação dos componentes necessários para executar os ports é uma etapa separada da compilação do launcher.

</details>

## Avisos e licença

O Sen614 é um projeto independente e não possui vínculo com fabricantes de hardware, publicadoras de jogos ou mantenedores dos ports.

O launcher não incentiva nem apoia a pirataria. Não baixa, hospeda, distribui ou inclui arquivos de jogos, chaves criptográficas de jogos ou firmwares de consoles.

O código próprio do Sen614 não implementa obtenção de chaves, descriptografia de jogos ou quebra de DRM. Os arquivos originais do jogo são acessados somente para leitura durante a execução.

Ports e atualizações executam código externo com as permissões do usuário. O launcher não oferece isolamento completo da conta.

Consulte os [Termos de Uso](TERMS_OF_USE.md), o [Aviso Legal](DISCLAIMER.md) e a [Revisão de Segurança](docs/SECURITY-REVIEW.md).

O código original do Sen614 está sob a [Apache License 2.0](LICENSE). Os componentes de terceiros mantêm suas próprias licenças.

Consulte o [NOTICE](NOTICE) e as [licenças de terceiros](THIRD_PARTY_LICENSES.txt).