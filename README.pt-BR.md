# Sen614

[English](README.md) | **Português (Brasil)**

Launcher gráfico independente e de código aberto, escrito em Rust com Iced, para **VIctory-xmem (Xmem)** e **LarpCity**, atualmente compatível com **Fedora Linux x86_64 e GPU AMD**.

A interface do aplicativo oferece **inglês e português do Brasil**.

**Vídeo de demonstração:** [Assista ao Sen614 no YouTube](https://www.youtube.com/watch?v=xguVZ6WAhfA).

> **Aviso antipirataria e legal**
>
> - O Sen614 não incentiva nem apoia pirataria. Não baixa, hospeda, distribui ou inclui arquivos de jogos, ROMs, ISOs, chaves criptográficas de jogos ou firmwares de consoles.
> - O usuário deve fornecer seus próprios arquivos locais de jogos obtidos legalmente. **Os arquivos originais do jogo são acessados somente para leitura durante a execução.**
> - O código próprio do Sen614 não implementa obtenção de chaves, descriptografia de jogos ou quebra de DRM.
> - Os ports e runtimes externos são projetos separados, com licenças e termos próprios.
> - O Sen614 não possui vínculo com fabricantes de hardware, publicadoras de jogos ou mantenedores dos ports externos.
>
> Consulte os [Termos de Uso](TERMS_OF_USE.md), o [Aviso Legal](DISCLAIMER.md) e o [NOTICE](NOTICE).

## Ports disponíveis

Os dois ports ficam no mesmo launcher, cada um com seu próprio card e sua tela **Configurar este port**.

Por padrão, instalações, saves, caches, prefixos e logs ficam em locais separados por port. Componentes do runtime podem ser compartilhados, e o usuário pode selecionar diretórios existentes de instalação ou saves.

### VIctory-xmem

- Instalação gerenciada pelo launcher ou seleção de uma instalação compatível existente.
- Atualizações diretas do repositório oficial.
- Restauração da versão anterior.
- Remoção e recompilação do executável, preservando dependências e dados do usuário.

### LarpCity

Integrado inicialmente na versão **`v1.3.1-linux-rc.4 — Linux/Proton`**, usando o pacote oficial **Linux FULL**.

- Instalação gerenciada pelo launcher ou seleção manual de uma instalação Linux FULL existente.
- Canais independentes de atualização estável e de teste.
- Restauração da versão anterior nas instalações gerenciadas.
- Seleção de uma pasta de save existente.
- Gerenciamento do runtime gráfico por port.

A instalação manual deve conter `bin/larp.exe` e os componentes do pacote Linux FULL, incluindo `bin/fsr`.

**As instalações manuais do LarpCity são atualizadas externamente.** As ações de atualização e restauração de versões do launcher atendem às instalações gerenciadas. Ações de desinstalação e reinstalação do LarpCity ainda não estão disponíveis.

## Configurações gráficas e runtime

O ambiente gerenciado usa componentes privados de **GE-Proton e Mesa RADV**, sem substituir o driver Mesa do sistema. Instalações existentes do Xmem mantêm sua própria configuração de runtime.

**Cada port controla suas configurações gráficas pelo menu nativo.** O launcher não impõe presets gráficos, qualidade de upscaling ou limites de FPS.

O painel de runtime do LarpCity permite:

- Adotar o RADV fornecido pela base Xmem.
- Manter o RADV selecionado ou acompanhar o RADV do Xmem.
- Restaurar o RADV anterior.
- Consultar e atualizar o GE-Proton dentro da família aceita.
- Restaurar o GE-Proton anterior.
- Marcar uma combinação de runtime como funcional e restaurar essa seleção depois.

As seleções de RADV e GE-Proton podem ser restauradas de forma independente. Componentes incluídos no pacote Proton voltam junto com ele.

**Limitação importante da instalação:** o LarpCity depende atualmente de uma base de runtime Xmem compatível e já preparada. Seu instalador verifica esses componentes, mas não prepara toda a base compartilhada de forma independente.

Alguns componentes da base ainda apontam para a revisão Xmem `6d35379e9622b490ffcd1ff6b77da212c4554aa5`. Instalar uma revisão qualquer do Xmem não garante que esses requisitos estejam disponíveis.

## Atualizações e recuperação

- Cada port utiliza sua própria fonte oficial de atualização.
- As atualizações incluem as verificações aplicáveis de origem, estrutura do pacote e integridade.
- Versões gerenciadas do LarpCity são instaladas em diretórios separados.
- A versão gerenciada anterior é preservada para restauração.
- Atualizações gerenciadas do LarpCity criam uma cópia de recuperação da pasta de save selecionada, quando presente.

Restaurar o port recupera a versão do port. Os backups de saves são cópias de recuperação; a restauração do port não substitui automaticamente os saves ativos.

As atualizações executam código fornecido por projetos externos. Verificações de integridade não garantem que esse código esteja livre de falhas de segurança.

## Requisitos e compatibilidade

| Requisito | Detalhes |
| --- | --- |
| **Sistema operacional** | Fedora Linux `x86_64`. Validado no **Fedora KDE 45**. As verificações de compatibilidade atualmente recusam outras distribuições. |
| **GPU** | GPU AMD detectada no PCI. Os recursos gráficos necessários dependem do hardware, port e runtime. |
| **Recursos da CPU** | `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `movbe`, `xsave`, `sse4_2`, `ssse3`, `popcnt`, `cx16`. |
| **Memória** | Recomendados 24 GiB ou mais. O launcher avisa abaixo de 24.576 MiB. |
| **Sessão do usuário** | Executar como usuário comum, com uma sessão de usuário `systemd` ativa. |
| **Instalação de pacotes** | Pacotes Fedora ausentes são instalados pelo Polkit, com autorização do usuário. |
| **Arquivos do jogo** | Cópia local obtida legalmente e fornecida pelo usuário. |
| **Sessão gráfica do LarpCity** | X11 ou XWayland, `DISPLAY` válido e arquivo `XAUTHORITY` acessível. |
| **Dispositivo de renderização do LarpCity** | O script atual usa `/dev/dri/renderD128`; sistemas com várias GPUs podem precisar de adaptação adicional. |
| **Base de runtime do LarpCity** | Os componentes compatíveis do Xmem descritos acima devem estar disponíveis. |

Os testes usaram um ambiente Fedora existente, sem uma nova validação desta versão multiport em instalação limpa. Pacotes compartilhados já instalados podem alterar a quantidade de dependências baixadas.

Dispositivos de controle são expostos ao runtime isolado do LarpCity. A compatibilidade depende do port e do runtime; isso não garante suporte a todos os controles.

As integrações opcionais incluem `ffplay` para música do menu, MangoHud nas formas de execução compatíveis e `wl-copy` para copiar o arquivo de diagnóstico no Wayland.

## Download e instalação

Os downloads publicados ficam na página de [Releases do Sen614](https://github.com/SeNeTiCo/launcher-Sen614/releases).

**Versão 0.5.0:** consulte as [notas de release](docs/releases/0.5.0.md). As alterações foram compiladas e testadas localmente. Um AppImage com essas alterações ainda não está incluído; AppImages anteriores não contêm os novos recursos.

Para uma release em AppImage:

```bash
chmod +x ./Sen614-*.AppImage
./Sen614-*.AppImage
```

Execute o launcher como usuário comum, sem `sudo`.

### Configuração do Xmem

1. Instale o ambiente Xmem gerenciado ou selecione uma instalação compatível existente.
2. Autorize os pacotes Fedora ausentes quando solicitado.
3. Selecione a pasta local do jogo quando necessário.
4. Inicie o port e use o menu nativo para configurar os gráficos.

Monte e desbloqueie discos externos ou criptografados antes de selecionar seus diretórios.

### Configuração do LarpCity

1. Confirme que a base de runtime Xmem compatível já está disponível.
2. Selecione o card do LarpCity.
3. Instale o pacote Linux FULL gerenciado ou abra **Configurar este port** para selecionar uma instalação existente.
4. Selecione a pasta do jogo e, opcionalmente, uma pasta de save existente.
5. Inicie o LarpCity e configure os gráficos pelo menu nativo.

O LarpCity ainda não oferece um fluxo de primeira instalação totalmente independente em um sistema limpo.

Os dados gerenciados ficam em `~/.local/share/victory-xmem-launcher` ou em `$XDG_DATA_HOME/victory-xmem-launcher`, quando `XDG_DATA_HOME` está definido. Instalações e saves selecionados manualmente permanecem nos locais escolhidos.

## Logs e diagnóstico

Cada port possui seus próprios logs de sessão. O launcher oferece:

- Compactação em segundo plano com verificação de integridade.
- Retenção limitada dos logs de sessões arquivadas.
- Exportação de diagnóstico filtrado em `.txt` durante a sessão.
- Registros de FPS, tempos de quadro, memória e geração de quadros quando emitidos pelo port.

**Limitação conhecida:** o filtro de privacidade pode ocultar campos técnicos posteriores a determinados caminhos de arquivo. Os dados completos permanecem no log local original, bruto ou arquivado.

Revise o diagnóstico exportado antes de compartilhar. Logs brutos e saves devem ficar fora do repositório público.

## Escopo de segurança

O launcher valida caminhos, resolve links simbólicos na seleção manual de instalações e protege a pasta selecionada do jogo com uma montagem somente para leitura durante a execução.

O script de execução do LarpCity usa caminhos fixos para ferramentas do sistema e execução isolada do Python.

Essas proteções não oferecem isolamento completo da conta do usuário:

- Scripts de preparação e atualização do Xmem executam com as permissões do usuário.
- O LarpCity compartilha recursos necessários para gráficos e entrada, incluindo acesso ao X11/XWayland.
- Executáveis selecionados manualmente continuam sendo código em que o usuário confia.
- Projetos externos, runtimes, drivers e bibliotecas do sistema possuem seus próprios riscos de segurança.

Consulte a [revisão de segurança](docs/SECURITY-REVIEW.md) para conhecer o escopo da revisão e os avisos de dependências.

## Compilação a partir do código-fonte

O projeto usa a edição 2024 do Rust. O arquivo `rust-toolchain.toml` especifica o **Rust 1.100.1**.

```bash
cargo build --release --locked
```

Compilar o launcher não prepara automaticamente todo o ambiente de runtime necessário aos ports.

## Licença e componentes de terceiros

O código original do Sen614 está sob a **Apache License 2.0**.

Consulte [LICENSE](LICENSE), [NOTICE](NOTICE) e [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Bibliotecas e assets incluídos mantêm suas próprias licenças, incluindo:

- Iced, Serde, TOML, thiserror, quick-xml, regex e rustix.
- Fira Sans — OFL-1.1.
- *Synth Wave by Alex*, de Alex McCulloch — CC0-1.0.

Os projetos externos utilizados pelo launcher incluem VIctory-xmem, LarpCity, GE-Proton, Mesa RADV, vkd3d-proton, xwin, DirectXShaderCompiler, DXVK e FidelityFX SDK. Cada projeto mantém sua própria licença.
