# Sen614

[English](README.md) | **Português (Brasil)**

Launcher gráfico independente e de código aberto, escrito em Rust (Iced), criado exclusivamente para simplificar a preparação do ambiente Linux, a configuração e a execução do port **VIctory-xmem** no Fedora Linux com GPU AMD.

## Demonstração em vídeo

Veja como o Sen614 funciona no vídeo de demonstração:

[![Assista à demonstração do Sen614 no YouTube](https://img.youtube.com/vi/xguVZ6WAhfA/hqdefault.jpg)](https://youtu.be/xguVZ6WAhfA)

**[▶ Assistir à demonstração no YouTube](https://youtu.be/xguVZ6WAhfA)**

> **Aviso importante — Política Antipirataria e Conformidade Legal**
>
> * O **Sen614 não incentiva, não facilita, não tolera e não tem qualquer vínculo com pirataria**.
> * O aplicativo **não baixa, não hospeda, não distribui, não indexa e não inclui arquivos de jogos, ROMs, ISOs de jogos, chaves criptográficas de jogos ou firmwares de consoles**. Os downloads técnicos do instalador são o port, seus runtimes, ferramentas, SDKs e dependências, sujeitos às respectivas licenças e condições de uso.
> * O **código próprio do launcher não implementa obtenção de chaves de jogos, descriptografia de jogos ou quebra de DRM**. Essa descrição se refere ao Sen614; o port e os runtimes são projetos externos e devem ser considerados separadamente.
> * O Sen614 atua estritamente como uma ferramenta técnica independente para preparar o ambiente e executar de maneira mais simples o port **VIctory-xmem**, exigindo que o usuário forneça localmente seus próprios arquivos **obtidos de forma 100% legal**.
> * **Por enquanto, o VIctory-xmem (Xmem) é o único port integrado e suportado pelo aplicativo.**

## Apoie o projeto

O Sen614 é útil para você? Você pode deixar um café no Ko-fi como agradecimento pelo trabalho por trás do app. A doação é totalmente opcional.

**[☕ Apoiar o Sen614 no Ko-fi](https://ko-fi.com/senetico)**

---

## Estado do suporte e ambiente de teste

* **Port único no momento:** Embora a interface possua estrutura de perfis e seleção de port, atualmente **apenas o VIctory-xmem** está implementado.
* **Ambiente testado:** O aplicativo **só foi testado no Fedora KDE 45 (x86-64)** com GPU AMD.
* **Condição real do ambiente de teste:** A máquina usada nos testes já possuía **OBS Studio** e **ChatGPT** instalados antes da execução do launcher. Como pacotes e bibliotecas compartilhadas já podiam estar presentes nesse sistema, a quantidade exata de pacotes baixados pode variar em uma instalação limpa do Fedora.
* **Restrições de sistema:** A inspeção inicial recusa outras distribuições Linux, arquiteturas diferentes de `x86_64` e sistemas sem GPU AMD detectada. Outras versões do Fedora geram aviso e não foram testadas.
* **Limites de compatibilidade:** O funcionamento depende do hardware e do runtime; não há garantia de compatibilidade com todas as GPUs AMD ou com todos os recursos gráficos (como geração de quadros ML).

---

## O que o Sen614 faz (e o que não faz)

### O que faz

* **Interface bilíngue:** Português e inglês.
* **Inspeção do sistema:** Verifica Fedora x86-64, GPU AMD, instruções da CPU, memória RAM total e ferramentas necessárias.
* **Validação técnica básica da pasta local:** Verifica se o diretório fornecido pelo usuário contém a estrutura mínima, o executável e o manifesto esperados pelo port antes de iniciar (não realiza verificação integral dos arquivos nem altera arquivos do jogo).
* **Instalação do ambiente do port VIctory-xmem (Xmem):** Baixa o código-fonte público do port, compila e instala o executável `victory.exe`, instala pacotes Fedora ausentes (mediante autorização do usuário), baixa o runtime e dependências externas de terceiros (sujeitos às respectivas licenças) e prepara um ambiente privado em diretório próprio.
* **Preparação de shaders e execução:** Executa os modos `shaders`, `warm` e `play` do `VIctory-xmem` com acompanhamento de atividade e opção de encerramento da sessão.
* **Configurações e perfis:** Oferece presets (Mínimo, Médio e Alto), ajustes manuais validados, perfis locais e seleção de pasta de saves existente.
* **Manutenção:** Permite atualizar o port, restaurar a versão anterior, recompilar apenas o executável e desinstalar o executável do port.
* **Diagnóstico:** Mantém logs locais e exporta um arquivo TXT filtrado para compartilhamento.

### O que NÃO faz

* **Não baixa, não hospeda e não distribui arquivos de jogos, ROMs, ISOs de jogos, chaves criptográficas de jogos ou firmwares de consoles.**
* **Não incentiva pirataria**, não fornece links, instruções ou suporte para obtenção não autorizada de jogos ou conteúdo de terceiros.
* **Não implementa, em seu código próprio, obtenção de chaves de jogos, descriptografia de jogos ou quebra de DRM.** A afirmação descreve o launcher; não constitui uma auditoria de todos os componentes externos que ele executa.
* **Não substitui o driver Mesa do sistema** (compila e usa um driver Vulkan privado apenas na sessão do port).
* **Não instala o Windows completo** (cria apenas um prefixo Wine privado configurado para o port).
* **Não desbloqueia discos criptografados** nem coleta senhas de volumes externos.
* **Não executa outros ports** além do VIctory-xmem nesta versão.

---

## Requisitos verificados pelo código

| Item | Regra verificada |
| --- | --- |
| **Sistema operacional** | Fedora Linux `x86_64` (testado apenas no **Fedora KDE 45**). |
| **GPU** | Dispositivo de vídeo AMD detectado no barramento PCI (`0x1002`). |
| **CPU** | Instruções `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `movbe`, `xsave`, `sse4_2`, `ssse3`, `popcnt`, `cx16`. |
| **Sessão e permissões** | Usuário comum com `systemd` do usuário ativo. Autenticação via **Polkit** (`pkexec`) apenas para instalar pacotes Fedora ausentes. |
| **Memória RAM** | Emite aviso abaixo de `24.576 MiB` (não é bloqueio absoluto nem garantia de desempenho). |
| **Rede** | Necessária para baixar pacotes, runtime, SDKs, código-fonte e crates que ainda não estejam em cache. |
| **Armazenamento** | Espaço adicional aos arquivos do jogo para runtime, SDKs, toolchains, compilação e caches. |
| **Arquivos do jogo** | **Fornecidos exclusivamente pelo usuário a partir de cópia obtida legalmente.** O launcher apenas valida a pasta local e não baixa nem distribui jogos. |

---

## Baixar e usar

Baixe o aplicativo Linux x86-64 **`Sen614-0.1.0-x86_64.AppImage`** na página de **[Releases do Sen614](https://github.com/SeNeTiCo/launcher-Sen614/releases)**. **Não é necessário baixar o código-fonte nem compilar o launcher.**

1. No Fedora 45 KDE, conceda permissão de execução nas propriedades do arquivo e abra-o com dois cliques como **usuário comum** (não use `sudo`). Se preferir, execute pelo terminal na pasta do arquivo:
   ```bash
   chmod +x ./Sen614-0.1.0-x86_64.AppImage
   ./Sen614-0.1.0-x86_64.AppImage
   ```
2. Escolha o idioma e selecione a **sua pasta local contendo os arquivos da sua cópia legalmente obtida**.
   * Se a pasta estiver em SSD externo ou volume com senha, monte e desbloqueie o disco no gerenciador de arquivos antes de selecionar.
3. Inicie a instalação e autorize pelo Polkit a instalação dos pacotes Fedora ausentes.
4. Aguarde o download dos componentes técnicos do ambiente, a compilação do port e a validação final.
5. Escolha o preset/ajustes desejados, clique em **Preparar shaders** e depois em **Jogar**.

---

## O que é baixado e instalado (transparência completa)

O Sen614 prepara um ambiente privado (em `~/.local/share/victory-xmem-launcher` ou `$XDG_DATA_HOME/victory-xmem-launcher`) para compilar e executar o **VIctory-xmem**. **Nenhum arquivo de jogo ou conteúdo protegido por direitos autorais de jogos é baixado em nenhuma etapa.**

### 1. Pacotes do sistema (Fedora / DNF5)

* O instalador possui uma **lista aprovada de 226 nomes de pacotes Fedora** (214 do perfil base + 12 complementos).
* Ele verifica quais já estão instalados e solicita ao `dnf5` (com `install_weak_deps=True`) a instalação **apenas dos ausentes** e suas dependências.
* A quantidade real baixada varia conforme os pacotes já presentes no computador (no ambiente de teste Fedora KDE 45 com OBS e ChatGPT instalados, a transação registrou **207 RPMs** instalados, com cerca de **867 MiB de download** e **3 GiB adicionais de espaço ocupado nessa etapa**). Esses valores se referem somente aos RPMs dessa transação; não incluem os downloads e o armazenamento de GE-Proton, toolchains, SDKs e demais componentes externos.

### 2. Componentes externos baixados pelo instalador inicial

As versões abaixo correspondem ao instalador inicial (commit `b581f7e0a8086158953a64068ba29305d5450d68` do VIctory-xmem). Atualizações futuras do port podem alterar scripts e dependências.

| Componente | Versão / Referência inicial | Finalidade |
| --- | --- | --- |
| **VIctory-xmem** | Commit `b581f7e0a8086158953a64068ba29305d5450d68` | Código-fonte e scripts do port. |
| **GE-Proton** | `GE-Proton11-16-x86_64` | Runtime Wine privado usado para executar o port. |
| **Rust / Rustup** | Toolchains `1.98.1` e `1.100.1` + target `x86_64-pc-windows-msvc` | Compilação do port em ambiente dedicado (`toolchains/`). |
| **Crates Rust do port** | Conforme `Cargo.lock` do VIctory-xmem | Bibliotecas Rust necessárias para compilar `victory.exe`. |
| **xwin** | `0.10.0` (removido após uso) | Utilitário temporário para obter headers e libs MSVC/Windows SDK. |
| **MSVC e Windows SDK** | Resolvidos pelo `xwin` (sem versão fixa no comando) | Cross-compilation do port em `deps/msvc`. |
| **Mesa RADV** | `mesa-26.3.1` + patches do port | Compilado como driver Vulkan AMD privado (`deps/mesa-inst`). |
| **vkd3d-proton** | Commit `71cae091b06571e51446cf2a937f0b04c237c04d` + patches e submódulos | Tradução D3D12 para Vulkan (`d3d12.dll`, `d3d12core.dll`). |
| **DXC** | `v1.9.2609` (`dxc_2026_09_29.zip`) | Extração de `dxcompiler.dll` e `dxil.dll`. |
| **DXVK** | `3.1.1` | Extração apenas de `dxgi.dll` (x64). |
| **D3DCompiler 47** | Objeto fixado do projeto `fxc2` | Compilação de shaders (`d3dcompiler_47.dll`). |
| **FidelityFX SDK** | `v2.4.0` | DLLs de upscaling e geração de quadros (`deps/fsr4`). |
| **AMD FFX Driver** | `amdxcffx64_v4.1.1_398EA93C15D554EFB7ECE1F4CD057554.xz` | Componente AMD (`amdxcffx64.dll`) para FidelityFX. |
| **Ambiente Python local** | `meson`, `mako`, `pyyaml`, `packaging` (+ transitivas como `MarkupSafe`) | Ambiente virtual (`deps/venv`) para configurar e gerar builds. |

* **Verificação de integridade:** O GE-Proton possui verificação SHA-512 no launcher; `xwin`, DXC, DXVK, D3DCompiler 47, FidelityFX e AMD FFX possuem verificação SHA-256 nos scripts do setup inicial. Os pacotes Python e os SDKs obtidos pelo `xwin` não têm versão congelada no comando inicial.
* **Compilação e prefixo:** O setup compila Mesa, vkd3d-proton e `victory.exe`, cria o prefixo Wine privado e o configura como Windows 11 (`winecfg -v win11`).

### 3. Contagens observadas e limites da medição

Para evitar números imprecisos, a tabela abaixo resume o que foi efetivamente observado nos levantamentos técnicos:

| Medida | Valor observado | Significado real |
| --- | ---: | --- |
| Lista aprovada de pacotes Fedora no código | 226 | Nomes verificados pelo instalador; **não** é total fixo de downloads. |
| Transação RPM registrada na máquina de teste | 207 | Pacotes instalados pelo DNF no Fedora KDE 45 (com OBS e ChatGPT já instalados). |
| Reconstrução histórica sem 7 pacotes prévios | 214 | Estimativa histórica para o mesmo estado de repositórios; **não** é ensaio limpo. |
| Inventário RPM ampliado no ambiente local | 829 | Inclui bibliotecas já presentes no sistema e cadeias opcionais; **não** significa 829 downloads. |
| Crates do port baixadas no log observado | 82 | Downloads únicos registrados no `installation.log` (de 100 entradas no lockfile do port). |
| Componentes `rustup` baixados | 13 | Registrados na preparação das duas toolchains Rust. |

> **Nota de transparência:** O total exato de todos os artefatos baixados em uma instalação 100% limpa do Fedora KDE 45 ainda não foi medido em ambiente isolado (VM/container).

---

## Recursos opcionais e integrações

A música, o overlay e a integração de clipboard usam ferramentas opcionais que não são solicitadas explicitamente pela lista de pacotes do instalador. Já as ferramentas de diálogos e abertura de links fazem parte dessa lista e são instaladas quando ausentes:

* **Música do menu:** Já incluída no aplicativo; reproduzida via `/usr/bin/ffplay` quando disponível. O instalador não solicita explicitamente o pacote que fornece `ffplay`.
* **Overlay de FPS:** Detecta **MangoHud** previamente instalado (o launcher não instala nem altera configurações do MangoHud).
* **Clipboard (Wayland):** Usa `/usr/bin/wl-copy` na exportação de diagnósticos. O instalador não solicita explicitamente o pacote `wl-clipboard`.
* **Diálogos e links:** Usa `kdialog` e `xdg-open`. Os pacotes `kdialog` e `xdg-utils` estão na lista aprovada e são instalados quando ausentes.

---

## Configurações, atualização e desinstalação

* **Configuração inicial:** Preset **Mínimo**, perfil `series-x`, saída `1920x1080` e geração de quadros ML (ajustável pelo usuário). O perfil `series-s` desativa geração de quadros e FSR 4, limitando a saída até `1920x1080`.
* **Verificar e atualizar:** Executa o `update.sh` do port (`origin/main`, build `release` de `victory`) preservando o estado anterior.
* **Restaurar anterior:** Reverte o código/executável do port para o estado salvo anteriormente.
* **Reinstalar:** Recompila apenas o `victory.exe` usando Cargo offline e dependências já presentes, mantendo backup em caso de falha.
* **Desinstalar:** Remove **somente o executável do port**. Pacotes Fedora, dependências, prefixo, saves, caches e configurações são preservados (não executa `dnf remove`).

---

## Armazenamento, logs e privacidade

Os dados gerenciados ficam em `~/.local/share/victory-xmem-launcher` (ou `$XDG_DATA_HOME/victory-xmem-launcher`), organizados em `config.toml`, `profiles.toml`, `installation.toml`, `runtimes/`, `toolchains/`, `versions/`, `data/`, `logs/` e `downloads/`.

* **Logs:** A saída completa das sessões é salva localmente e arquivada em `.xz`.
* **Exportar diagnóstico:** Gera um arquivo `.txt` separado, filtrando caminhos pessoais e dados sensíveis identificados. Como `config.toml` e os logs brutos contêm caminhos locais, use sempre a função de exportação e revise o arquivo antes de compartilhar.

---

## Compilar o launcher a partir do código-fonte

O launcher usa Rust edição 2024 (`rust-toolchain.toml` define `1.100.1`). Na pasta com `Cargo.toml`:

```bash
cargo build --release --locked
```

*Nota: Executar o binário já compilado não baixa as 257 crates do grafo Linux usadas para compilar o próprio launcher.*

---

## Conformidade legal, direitos autorais e responsabilidade do usuário

O Sen614 foi projetado para operar em conformidade com as leis de direitos autorais e propriedade intelectual:

1. **Natureza estritamente técnica e materiais de terceiros:** O Sen614 é uma interface gráfica e orquestradora de ambiente de compilação e execução no Linux. O pacote do launcher não inclui os arquivos do jogo necessários à execução. Ele utiliza bibliotecas, fontes, música, presets e recursos visuais de terceiros, que mantêm suas respectivas licenças e avisos. Consulte `THIRD_PARTY_LICENSES.txt`. A autorização de redistribuição das imagens em `assets/images` ainda não está documentada nos avisos do projeto.
2. **Proibição de pirataria e política de moderação:** Este projeto **não incentiva, não apoia e não facilita a pirataria**. Solicitações, links, instruções ou discussões sobre como obter, baixar ou extrair arquivos de jogos de forma não autorizada não são permitidos em *Issues*, *Pull Requests* ou canais ligados ao projeto. A moderação cabe aos mantenedores, que analisarão os conteúdos e poderão removê-los, encerrar discussões e bloquear participantes que violem essa política. Essa é uma regra de participação nos canais do projeto, não um mecanismo automático do aplicativo.
3. **Escopo do launcher quanto a DRM:** O código próprio do Sen614 não implementa funções de obtenção de chaves de jogos, descriptografia de jogos ou quebra de DRM. O launcher prepara e inicia programas externos; esta declaração descreve suas próprias funções e não certifica o comportamento de todas as versões do port ou dos runtimes externos.
4. **Responsabilidade exclusiva do usuário:** O usuário é o único e exclusivo responsável por garantir que possui o direito legal de uso sobre os arquivos locais que escolher apontar no aplicativo, bem como por cumprir a legislação aplicável em sua jurisdição e os termos de licença de terceiros.
5. **Independência e ausência de afiliação:** O Sen614 é um projeto independente, sem vínculo, patrocínio ou endosso de fabricantes de hardware, desenvolvedoras/publicadoras de jogos ou dos mantenedores dos projetos externos listados abaixo. Todas as marcas registradas mencionadas pertencem aos seus respectivos proprietários.

Para os termos completos de uso e isenção de responsabilidade, consulte `TERMS_OF_USE.md` e `DISCLAIMER.md`.

---

## Licença e créditos

* **Licença do Sen614:** **Apache License 2.0 (`Apache-2.0`)**. Consulte `LICENSE`, `NOTICE`, `THIRD_PARTY_LICENSES.txt`, `TERMS_OF_USE.md` e `DISCLAIMER.md`.
* **Música incluída:** *Synth Wave by Alex*, por Alex McCulloch (Pro Sensory) — Licença **CC0 1.0 Universal (`CC0-1.0`)** ([OpenGameArt](https://opengameart.org/content/synth-wave-by-alex)).
* **Bibliotecas do launcher:** Iced (interface gráfica), Serde, TOML, thiserror, quick-xml, regex e rustix. As licenças e os avisos correspondentes estão em `THIRD_PARTY_LICENSES.txt`.
* **Fonte:** Fira Sans — SIL Open Font License 1.1; veja os avisos em `THIRD_PARTY_LICENSES.txt`.
* **Presets e descrições de opções:** O catálogo em `config/xmem` utiliza presets e descrições provenientes do VIctory-xmem, commit `b581f7e0a8086158953a64068ba29305d5450d68`, sob `GPL-3.0-or-later`. Esse crédito se refere aos dados de configuração e às descrições usados no launcher; o programa VIctory-xmem é executado externamente. Consulte `config/xmem/README.md` e `THIRD_PARTY_LICENSES.txt`.
* **Projetos externos utilizados pelo ambiente do port:** [VIctory-xmem](https://github.com/lobomfz/VIctory-xmem), [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom), [Mesa](https://gitlab.freedesktop.org/mesa/mesa), [vkd3d-proton](https://github.com/HansKristian-Work/vkd3d-proton), [xwin](https://github.com/Jake-Shadle/xwin), [DirectXShaderCompiler](https://github.com/microsoft/DirectXShaderCompiler), [DXVK](https://github.com/doitsujin/dxvk) e [FidelityFX SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK). Cada projeto mantém sua própria licença.
