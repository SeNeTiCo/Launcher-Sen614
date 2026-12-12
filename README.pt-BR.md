# Sen614 v0.5.0 "Fusion"

[English](README.md) | **Português (Brasil)**

**VIctory-xmem (Xmem) e LarpCity no mesmo launcher para Fedora Linux com GPU AMD.**

Instale, abra e atualize seus ports em uma interface em português ou inglês. Use instalações e saves que você já tem e ajuste os gráficos pelo menu do próprio port.

[▶ Veja o Fusion em ação](https://youtu.be/exh24Iy06N4) · [Downloads](https://github.com/SeNeTiCo/launcher-Sen614/releases) · [Apoie no Ko-fi](https://ko-fi.com/senetico)

## O que você pode fazer

- Gerenciar Xmem e LarpCity no mesmo aplicativo, com instalações, saves e logs separados por padrão.
- Instalar pelo launcher ou selecionar uma instalação compatível existente.
- Atualizar os ports e voltar à versão anterior nas instalações gerenciadas compatíveis.
- Escolher entre versões estáveis e de teste do LarpCity.
- Guardar uma combinação funcional dos componentes gráficos do LarpCity e restaurá-la depois.
- Exportar um diagnóstico para ajudar a investigar problemas.

O launcher usa componentes gráficos próprios do ambiente dos ports, sem substituir o driver Mesa do sistema.

**Mais constância nos quadros do LarpCity:** nos testes do desenvolvedor no Fedora KDE 45 com GPU AMD, reutilizar a camada gráfica do Xmem pelo Fusion melhorou a regularidade dos quadros. Na percepção do desenvolvedor, a sensação ao jogar lembra a experiência no PS3. O resultado pode variar conforme o hardware, a cena e as configurações.

## Compatibilidade e consumo observado

O Sen614 é voltado para **Fedora Linux x86_64 com GPU AMD**. Você precisa fornecer sua própria cópia local do jogo, obtida legalmente.

Estes foram os valores observados no teste do desenvolvedor:

| Item | Resultado do teste |
| --- | --- |
| **Sistema** | Fedora KDE 45 |
| **GPU** | AMD |
| **Configuração gráfica** | Preset Series X, qualidade alta |
| **Memória reportada (Commit)** | Aproximadamente **6,9 GB** |
| **VRAM** | Aproximadamente **10,6 GB** |

Esses valores mostram o consumo naquele momento, não os requisitos mínimos. O consumo pode variar conforme a cena e as configurações. Commit é a leitura do overlay; considere também a RAM usada pelo sistema e por outros aplicativos.

## Download e primeiros passos

**A v0.5.0 está disponível como código-fonte; o AppImage do Fusion ainda não está incluído.** AppImages anteriores não têm as novidades desta versão. Consulte as [notas da atualização](docs/releases/0.5.0.md).

Para uma versão disponível em AppImage, baixe o arquivo na página de [Releases](https://github.com/SeNeTiCo/launcher-Sen614/releases), permita sua execução e abra:

```bash
chmod +x ./Sen614-*.AppImage
./Sen614-*.AppImage
```

Execute sem `sudo`.

1. Escolha **Xmem** ou **LarpCity** no launcher.
2. Instale pelo aplicativo ou use **Configurar este port** para selecionar uma instalação existente.
3. Selecione a pasta do jogo e, se quiser, uma pasta de saves existente.
4. Autorize a instalação dos pacotes necessários quando solicitado.
5. Inicie o port e ajuste os gráficos pelo menu dele.

**Para usar o LarpCity, você precisa primeiro de uma base Xmem compatível já preparada.** O launcher ainda não instala essa base de forma independente para o LarpCity.

## Antes de começar

- Instalações manuais do LarpCity são atualizadas fora do launcher. Desinstalação e reinstalação do LarpCity ainda não estão disponíveis.
- Atualizações gerenciadas do LarpCity guardam a versão anterior e uma cópia de recuperação dos saves, quando presentes. Voltar à versão anterior não restaura os saves automaticamente.
- A compatibilidade com controles depende do port e dos componentes usados por ele.
- Computadores com várias GPUs podem precisar de ajustes adicionais.
- Os testes foram feitos em um Fedora já configurado; a instalação desta versão em um sistema limpo ainda não foi validada.

## Precisa de ajuda?

Exporte o diagnóstico pelo launcher e revise o arquivo antes de compartilhar. Se faltarem informações, consulte o log local original. Não publique saves nem logs brutos com dados pessoais.

<details>
<summary>Detalhes técnicos e compilação</summary>

- O launcher aceita Fedora `x86_64` e verifica a presença de uma GPU AMD.
- A CPU precisa oferecer `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `movbe`, `xsave`, `sse4_2`, `ssse3`, `popcnt` e `cx16`.
- O aviso abaixo de **24 GiB de RAM** usa a máquina de referência como comparação e não bloqueia a execução.
- É necessária uma sessão de usuário `systemd` ativa. Pacotes ausentes são instalados pelo Polkit, com autorização.
- O LarpCity usa X11 ou XWayland, com `DISPLAY` e `XAUTHORITY` válidos. O script atual usa `/dev/dri/renderD128`.
- Instalações manuais do LarpCity precisam do pacote Linux FULL, incluindo `bin/larp.exe` e `bin/fsr`.
- O ambiente gerenciado usa GE-Proton e Mesa RADV privados. É possível restaurar seleções anteriores ou uma combinação marcada como funcional.
- Alguns componentes da base Xmem referenciam a revisão `6d35379e9622b490ffcd1ff6b77da212c4554aa5`; uma revisão qualquer não garante uma base compatível.
- Dados gerenciados ficam em `~/.local/share/victory-xmem-launcher`, ou em `$XDG_DATA_HOME/victory-xmem-launcher`. Pastas selecionadas manualmente permanecem no local escolhido.
- Integrações opcionais: `ffplay` para música, MangoHud nos caminhos compatíveis e `wl-copy` no Wayland.

Para compilar, use o Rust **1.100.1** indicado em `rust-toolchain.toml`:

```bash
cargo build --release --locked
```

A compilação não instala os componentes necessários para executar os ports. O código usa Rust com Iced.

</details>

## Apoie o desenvolvimento

Gostou do Sen614? Você pode apoiar o projeto pelo [Ko-fi](https://ko-fi.com/senetico). Toda contribuição é voluntária.

## Avisos e licença

O Sen614 é independente e não possui vínculo com fabricantes, publicadoras ou mantenedores dos ports. Não incentiva pirataria nem inclui ou baixa jogos, chaves ou firmware. Os arquivos originais do jogo são acessados somente para leitura durante a execução.

Ports e atualizações executam código externo com as permissões do usuário. O launcher não oferece isolamento completo da conta. Consulte os [Termos de Uso](TERMS_OF_USE.md), o [Aviso Legal](DISCLAIMER.md) e a [revisão de segurança](docs/SECURITY-REVIEW.md).

Código original sob a [Apache License 2.0](LICENSE). Componentes de terceiros mantêm suas próprias licenças: [NOTICE](NOTICE) e [licenças de terceiros](THIRD_PARTY_LICENSES.txt).
