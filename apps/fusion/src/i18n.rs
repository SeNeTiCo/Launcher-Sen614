//! Portuguese and English UI text. Translation happens at presentation time,
//! leaving engine arguments, stored values and user paths intact.
use serde::{Deserialize, Serialize};
use std::{fmt, sync::OnceLock};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Portuguese,
    English,
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Portuguese => "Português",
            Self::English => "English",
        })
    }
}

impl Language {
    pub const ALL: [Self; 2] = [Self::Portuguese, Self::English];

    pub fn translate(self, text: &str) -> String {
        match self {
            Self::Portuguese => text.into(),
            Self::English => translate(text, 0),
        }
    }

    /// Exact lookup for static UI strings (for widgets that require `&str`).
    pub fn translate_static(self, text: &'static str) -> &'static str {
        match self {
            Self::Portuguese => text,
            Self::English => TRANSLATIONS
                .iter()
                .find(|(portuguese, _)| *portuguese == text)
                .map(|(_, english)| *english)
                .unwrap_or(text),
        }
    }
}

fn translate(text: &str, depth: usize) -> String {
    if let Some((_, english)) = TRANSLATIONS
        .iter()
        .find(|(portuguese, _)| *portuguese == text)
    {
        return (*english).into();
    }
    if depth < 4 {
        static TEMPLATES: OnceLock<Vec<Template>> = OnceLock::new();
        let templates = TEMPLATES.get_or_init(|| {
            TRANSLATIONS
                .iter()
                .filter(|(source, _)| source.contains('{'))
                .map(|(source, translated)| Template {
                    source: pieces(source),
                    translated: pieces(translated),
                })
                .collect()
        });
        for template in templates {
            if let Some(values) = capture(text, &template.source) {
                if template.translated.len() != values.len() + 1 {
                    continue;
                }
                let mut output = template.translated[0].to_string();
                for (value, suffix) in values.into_iter().zip(&template.translated[1..]) {
                    output.push_str(&translate(value, depth + 1));
                    output.push_str(suffix);
                }
                return output;
            }
        }
    }
    if text.contains('\n') {
        return text
            .split('\n')
            .map(|line| translate(line, depth + 1))
            .collect::<Vec<_>>()
            .join("\n");
    }
    text.into()
}

struct Template {
    source: Vec<&'static str>,
    translated: Vec<&'static str>,
}

fn pieces(template: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find('}') else {
            break;
        };
        parts.push(&rest[..start]);
        rest = &rest[start + end + 1..];
    }
    parts.push(rest);
    parts
}

fn capture<'a>(text: &'a str, parts: &[&str]) -> Option<Vec<&'a str>> {
    let mut rest = text.strip_prefix(parts[0])?;
    let mut values = Vec::new();
    for (index, suffix) in parts[1..].iter().enumerate() {
        // Adjacent fields cannot be disambiguated from formatted output.
        if suffix.is_empty() && index + 2 < parts.len() {
            return None;
        }
        let end = if index + 2 == parts.len() {
            rest.strip_suffix(suffix)?.len()
        } else {
            rest.find(suffix)?
        };
        values.push(&rest[..end]);
        rest = &rest[end + suffix.len()..];
    }
    rest.is_empty().then_some(values)
}

const TRANSLATIONS: &[(&str, &str)] = &[
    ("Compatibilidade", "Compatibility"),
    ("Configurações", "Settings"),
    ("Gerenciador", "Manager"),
    ("Fechar", "Close"),
    ("Voltar", "Back"),
    ("Verificando…", "Checking…"),
    ("Erro", "Error"),
    ("Aguardando", "Waiting"),
    (
        "Verificando compatibilidade do sistema no host…",
        "Checking system compatibility on the host…",
    ),
    (
        "Não foi possível concluir o preflight: {}",
        "Could not complete preflight: {}",
    ),
    ("Verificar novamente", "Check again"),
    ("Sistema: {}", "System: {}"),
    (
        "Esta tela apenas verifica o ambiente. Nada foi instalado ou alterado.",
        "This screen only checks the environment. Nothing was installed or changed.",
    ),
    ("Não suportado", "Unsupported"),
    ("Pacotes ausentes ({})", "Missing packages ({})"),
    ("Comandos ausentes no host", "Missing host commands"),
    (
        "Bibliotecas/versões mínimas ausentes",
        "Missing libraries/minimum versions",
    ),
    ("Avisos", "Warnings"),
    ("COMPATÍVEL", "COMPATIBLE"),
    ("FALTAM ITENS", "MISSING ITEMS"),
    ("NÃO SUPORTADO", "UNSUPPORTED"),
    (
        "Validação cancelada. Você pode tentar novamente quando quiser.",
        "Validation cancelled. You can try again whenever you want.",
    ),
    ("Informe a pasta do jogo.", "Enter the game folder."),
    ("Validando pasta do jogo…", "Validating game folder…"),
    (
        "Pasta do jogo validada (TitleId {}).",
        "Game folder validated (TitleId {}).",
    ),
    ("Pasta do jogo", "Game folder"),
    (
        "Configuração global usada por todos os ports: Xmem, larp-xmem, larp-more-better e futuros.",
        "Global setting used by all ports: Xmem, larp-xmem, larp-more-better and future ones.",
    ),
    ("Caminho da pasta do jogo", "Game folder path"),
    (
        "Cada port mantém a própria pasta de saves para evitar corrupção. Configure os saves em Configurar no port.",
        "Each port keeps its own save folder to prevent corruption. Configure saves in Configure on the port.",
    ),
    ("Validar e salvar", "Validate and save"),
    (
        "Informe a pasta que contém o jogo e clique em Validar e salvar.",
        "Enter the folder containing the game and click Validate and save.",
    ),
    (
        "Falha ao salvar o idioma: {}",
        "Failed to save language: {}",
    ),
    (
        "Falha ao carregar configuração do Fusion: {}",
        "Failed to load Fusion configuration: {}",
    ),
    (
        "Informe o caminho completo da pasta do jogo.",
        "Enter the full path to the game folder.",
    ),
    ("Erro: {}", "Error: {}"),
    ("Confirmação de cópia legal", "Legal copy confirmation"),
    (
        "Você confirma que obteve uma cópia legal do jogo e tem direito de usá-lo neste computador?",
        "Do you confirm that you obtained a legal copy of the game and have the right to use it on this computer?",
    ),
    (
        "Sem essa confirmação, a pasta do jogo não será validada nem salva.",
        "Without this confirmation, the game folder will not be validated or saved.",
    ),
    ("Sim, confirmo", "Yes, I confirm"),
    ("Não", "No"),
    ("Autorizar e instalar", "Authorize and install"),
    ("Cancelar", "Cancel"),
    ("O que falta instalar", "What needs to be installed"),
    (
        "O sistema pedirá sua senha (Polkit) para instalar pacotes no host:",
        "The system will ask for your password (Polkit) to install packages on the host:",
    ),
    ("Pacotes do sistema", "System packages"),
    ("Ferramentas", "Tools"),
    ("Instalação cancelada.", "Installation cancelled."),
    (
        "Instalação do larp-xmem cancelada.",
        "larp-xmem installation cancelled.",
    ),
    (
        "Instalação do larp-more-better cancelada.",
        "larp-more-better installation cancelled.",
    ),
    (
        "Distro não suportada para instalação automática de pacotes.",
        "Distro not supported for automatic package installation.",
    ),
    ("Instalando Xmem…", "Installing Xmem…"),
    (
        "Verificando dependências do Xmem…",
        "Checking Xmem dependencies…",
    ),
    ("Instalando larp-xmem…", "Installing larp-xmem…"),
    (
        "Verificando dependências do larp-xmem…",
        "Checking larp-xmem dependencies…",
    ),
    (
        "Instalando larp-more-better…",
        "Installing larp-more-better…",
    ),
    (
        "Verificando dependências do larp-more-better…",
        "Checking larp-more-better dependencies…",
    ),
    (
        "Restaurando versão anterior do Xmem…",
        "Restoring previous Xmem version…",
    ),
    (
        "Restaurando versão anterior do larp-xmem…",
        "Restoring previous larp-xmem version…",
    ),
    (
        "Restaurando versão anterior do larp-more-better…",
        "Restoring previous larp-more-better version…",
    ),
    (
        "Xmem em execução (o Fusion aguarda o término)…",
        "Xmem running (Fusion waits for it to finish)…",
    ),
    (
        "larp-xmem em execução (o Fusion aguarda o término)…",
        "larp-xmem running (Fusion waits for it to finish)…",
    ),
    (
        "larp-more-better em execução (o Fusion aguarda o término)…",
        "larp-more-better running (Fusion waits for it to finish)…",
    ),
    (
        "Xmem terminou (sucesso={}). Log: {}",
        "Xmem finished (success={}). Log: {}",
    ),
    (
        "larp-xmem terminou (sucesso={}). Log: {}",
        "larp-xmem finished (success={}). Log: {}",
    ),
    (
        "larp-more-better terminou (sucesso={}). Log: {}",
        "larp-more-better finished (success={}). Log: {}",
    ),
    ("Erro ao consultar Xmem: {}", "Error querying Xmem: {}"),
    (
        "Erro ao consultar larp-xmem: {}",
        "Error querying larp-xmem: {}",
    ),
    (
        "Erro ao consultar larp-more-better: {}",
        "Error querying larp-more-better: {}",
    ),
    (
        "Autorize a instalação dos pacotes necessários.",
        "Authorize installing the required packages.",
    ),
    ("Seleção de pasta cancelada.", "Folder selection cancelled."),
    ("Erro no seletor de pastas: {}", "Folder picker error: {}"),
    ("Pronto", "Ready"),
    ("Não instalado", "Not installed"),
    ("Xmem ausente", "Xmem missing"),
    ("Trabalhando…", "Working…"),
    (
        "Configure a pasta do jogo em Configurações para liberar o botão Jogar.",
        "Set the game folder in Settings to enable the Play button.",
    ),
    (
        "Instale ou adote o Xmem primeiro.",
        "Install or adopt Xmem first.",
    ),
    (
        "Instale ou adote o Xmem primeiro. O larp-xmem reutiliza o runtime e os componentes gráficos do Xmem.",
        "Install or adopt Xmem first. larp-xmem reuses Xmem's runtime and graphics components.",
    ),
    (
        "Instale ou adote o Xmem primeiro. O larp-more-better reutiliza o runtime e os componentes gráficos do Xmem.",
        "Install or adopt Xmem first. larp-more-better reuses Xmem's runtime and graphics components.",
    ),
    ("Configurar {}", "Configure {}"),
    ("Ocultar configuração", "Hide configuration"),
    ("Ocultar log", "Hide log"),
    ("Mostrar log", "Show log"),
    ("Status e log", "Status and log"),
    (
        "Tudo certo. Clique em Jogar para iniciar.",
        "All set. Click Play to start.",
    ),
    (
        "Sem linhas de log nesta sessão.",
        "No log lines in this session.",
    ),
    ("Abandonado", "Abandoned"),
    ("Xmem", "Xmem"),
    ("Jogar (Xmem)", "Play (Xmem)"),
    ("Instalar Xmem", "Install Xmem"),
    ("Configuração do Xmem", "Xmem configuration"),
    ("Xmem pronto — {}", "Xmem ready — {}"),
    ("Pasta do jogo: {}", "Game folder: {}"),
    (
        "Pasta do jogo não configurada — abra Configurações no canto superior direito.",
        "Game folder not set — open Settings in the top right corner.",
    ),
    (
        "Resolução, qualidade e demais gráficos continuam no menu do próprio Xmem.",
        "Resolution, quality and other graphics settings remain in Xmem's own menu.",
    ),
    ("Automático (padrão do Xmem)", "Automatic (Xmem default)"),
    ("Salvar", "Save"),
    ("Perfil do console", "Console profile"),
    (
        "Series X é o padrão. Series S usa menos memória (6–12 GB de VRAM).",
        "Series X is the default. Series S uses less memory (6–12 GB VRAM).",
    ),
    (
        "Pasta de saves (opcional — vazio usa o padrão do Xmem)",
        "Save folder (optional — empty uses Xmem default)",
    ),
    ("Restaurar versão anterior", "Restore previous version"),
    (
        "A instalação nova usa a pasta própria do Fusion. Se existir uma instalação v1 válida, ela é adotada no lugar sem mover arquivos.",
        "The new installation uses Fusion's own folder. If a valid v1 installation exists, it is adopted in place without moving files.",
    ),
    (
        "Os detalhes das operações do Xmem aparecem aqui.",
        "Xmem operation details appear here.",
    ),
    ("Instalação do Fusion", "Fusion installation"),
    ("Instalação v1 adotada no lugar", "Adopted v1 installation"),
    ("larp-xmem", "larp-xmem"),
    ("Jogar (larp-xmem)", "Play (larp-xmem)"),
    ("Instalar larp-xmem", "Install larp-xmem"),
    ("Configuração do larp-xmem", "larp-xmem configuration"),
    (
        "Usando uma instalação manual do larp-xmem.",
        "Using a manual larp-xmem installation.",
    ),
    (
        "Usando a instalação já encontrada no computador.",
        "Using the installation already found on this computer.",
    ),
    (
        "Usando a instalação do Fusion.",
        "Using the Fusion installation.",
    ),
    (
        "Resolução, qualidade e demais gráficos continuam no menu do próprio larp-xmem.",
        "Resolution, quality and other graphics settings remain in larp-xmem's own menu.",
    ),
    (
        "Automático (padrão do larp-xmem)",
        "Automatic (larp-xmem default)",
    ),
    ("Escolher pasta…", "Choose folder…"),
    ("Usar padrão", "Use default"),
    ("Pasta de saves (opcional)", "Save folder (optional)"),
    ("Pasta de saves em uso: {}", "Save folder in use: {}"),
    (
        "Escolha a pasta do jogo, a pasta saves ou a pasta 0009000000000001.",
        "Choose the game folder, the saves folder or the 0009000000000001 folder.",
    ),
    ("▾ Opções avançadas", "▾ Advanced options"),
    ("▸ Opções avançadas", "▸ Advanced options"),
    ("Usar esta instalação", "Use this installation"),
    (
        "Outra instalação do larp-xmem (avançado)",
        "Another larp-xmem installation (advanced)",
    ),
    (
        "Normalmente não é necessário: o Sen614 já encontrou o larp-xmem.",
        "Usually not needed: Sen614 already found larp-xmem.",
    ),
    ("Detalhes técnicos", "Technical details"),
    (
        "Versão ativa: {} | Versão anterior: {}",
        "Active version: {} | Previous version: {}",
    ),
    ("nenhuma", "none"),
    ("Pacote: {}", "Package: {}"),
    ("Logs: {}", "Logs: {}"),
    (
        "O pacote oficial RC.4 será baixado, verificado (SHA-256), extraído e validado. A pasta do jogo é configurada em Configurações.",
        "The official RC.4 package will be downloaded, verified (SHA-256), extracted and validated. The game folder is set in Settings.",
    ),
    ("larp-more-better", "larp-more-better"),
    ("Jogar (larp-more-better)", "Play (larp-more-better)"),
    ("Instalar larp-more-better", "Install larp-more-better"),
    (
        "Configuração do larp-more-better",
        "larp-more-better configuration",
    ),
    (
        "Usando uma instalação manual do larp-more-better.",
        "Using a manual larp-more-better installation.",
    ),
    (
        "Resolução, qualidade, gráficos e ajustes continuam no menu F10 do próprio larp-more-better.",
        "Resolution, quality, graphics and adjustments remain in larp-more-better's own F10 menu.",
    ),
    (
        "Automático (padrão do larp-more-better)",
        "Automatic (larp-more-better default)",
    ),
    (
        "Pasta que contém bin/larp.exe",
        "Folder containing bin/larp.exe",
    ),
    (
        "Pasta extraída do larp-more-better (contém bin/larp.exe)",
        "Extracted larp-more-better folder (contains bin/larp.exe)",
    ),
    ("Automático ({})", "Automatic ({})"),
    (
        "O pacote oficial v0.8.1 será baixado, verificado (SHA-256), extraído e validado. A pasta do jogo é configurada em Configurações.",
        "The official v0.8.1 package will be downloaded, verified (SHA-256), extracted and validated. The game folder is set in Settings.",
    ),
    (
        "Outra instalação do larp-more-better (avançado)",
        "Another larp-more-better installation (advanced)",
    ),
    (
        "Selecione uma pasta oficial v0.8.1 já extraída, contendo bin/larp.exe. Nada é movido ou alterado nela.",
        "Select an already extracted official v0.8.1 folder containing bin/larp.exe. Nothing is moved or changed in it.",
    ),
    ("Configuração: {}", "Configuration: {}"),
    (
        "Não foi possível consultar o estado do larp-more-better.",
        "Could not query the larp-more-better state.",
    ),
    (
        "Os detalhes das operações do larp-more-better aparecem aqui.",
        "larp-more-better operation details appear here.",
    ),
    (
        "Escolha a pasta de saves na janela do sistema…",
        "Choose the save folder in the system window…",
    ),
    (
        "Escolha a pasta da instalação na janela do sistema…",
        "Choose the installation folder in the system window…",
    ),
    (
        "Selecionar pasta de saves do larp-xmem",
        "Select larp-xmem save folder",
    ),
    (
        "Selecionar instalação do larp-xmem",
        "Select larp-xmem installation",
    ),
    (
        "Selecionar pasta de saves do larp-more-better",
        "Select larp-more-better save folder",
    ),
    (
        "Selecionar instalação do larp-more-better",
        "Select larp-more-better installation",
    ),
    ("Escolher pasta", "Choose folder"),
    (
        "Validando instalação manual do larp-xmem…",
        "Validating larp-xmem manual installation…",
    ),
    (
        "Validando instalação manual do larp-more-better…",
        "Validating larp-more-better manual installation…",
    ),
    (
        "Instalação manual selecionada: {}",
        "Manual installation selected: {}",
    ),
    (
        "Informe a pasta que contém o bin/larp.exe ou use “Escolher pasta…”.",
        "Enter the folder containing bin/larp.exe or use “Choose folder…”.",
    ),
    (
        "Informe uma pasta de saves, use “Escolher pasta…” ou “Usar padrão”.",
        "Enter a save folder, use “Choose folder…” or “Use default”.",
    ),
    ("Validando pasta de saves…", "Validating save folder…"),
    (
        "Validando pasta de saves do larp-xmem…",
        "Validating larp-xmem save folder…",
    ),
    (
        "Validando pasta de saves do larp-more-better…",
        "Validating larp-more-better save folder…",
    ),
    (
        "Configure a pasta do jogo em Configurações antes de salvar os saves.",
        "Set the game folder in Settings before saving saves.",
    ),
    ("Pasta de saves salva.", "Save folder saved."),
    (
        "Pasta de saves do larp-xmem salva: {}",
        "larp-xmem save folder saved: {}",
    ),
    (
        "Pasta de saves do larp-more-better salva: {}",
        "larp-more-better save folder saved: {}",
    ),
    (
        "Restaurando saves padrão do larp-xmem…",
        "Restoring larp-xmem default saves…",
    ),
    (
        "Restaurando saves padrão do larp-more-better…",
        "Restoring larp-more-better default saves…",
    ),
    (
        "Saves do larp-xmem voltaram ao padrão.",
        "larp-xmem saves restored to default.",
    ),
    (
        "Saves do larp-more-better voltaram ao padrão.",
        "larp-more-better saves restored to default.",
    ),
    ("Perfil do console salvo: {}.", "Console profile saved: {}."),
    (
        "Não foi possível salvar o perfil: {}",
        "Could not save the profile: {}",
    ),
    (
        "O seletor de pastas retornou um caminho inválido.",
        "The folder picker returned an invalid path.",
    ),
    (
        "Nenhum seletor de pastas encontrado no sistema. Instale zenity ou kdialog, ou informe o caminho manualmente.",
        "No folder picker found on the system. Install zenity or kdialog, or enter the path manually.",
    ),
    (
        "Não foi possível abrir o seletor de pastas: {}",
        "Could not open the folder picker: {}",
    ),
    (
        "O seletor de pastas falhou (código {}).",
        "The folder picker failed (code {}).",
    ),
    (
        "O seletor de pastas falhou: {}",
        "The folder picker failed: {}",
    ),
    ("Distro não suportada: {}", "Unsupported distro: {}"),
    (
        "Distro não suportada para catálogos do Fusion: {} {}",
        "Distro not supported for Fusion catalogs: {} {}",
    ),
    (
        "Arquitetura {} não suportada; o Fusion exige x86_64",
        "Architecture {} is not supported; Fusion requires x86_64",
    ),
    ("Usuário", "User"),
    ("Executando como usuário comum", "Running as a regular user"),
    (
        "Execute o Fusion como usuário comum, sem sudo/root",
        "Run Fusion as a regular user, without sudo/root",
    ),
    ("Pasta inicial", "Home folder"),
    ("Pasta inicial gravável", "Home folder is writable"),
    (
        "A pasta inicial não permite escrita para o Fusion",
        "The home folder is not writable for Fusion",
    ),
    ("GPU AMD", "AMD GPU"),
    ("GPU AMD detectada", "AMD GPU detected"),
    (
        "GPU AMD não encontrada; os ports antigos exigem AMD/RADV",
        "AMD GPU not found; legacy ports require AMD/RADV",
    ),
    ("Dispositivo de renderização", "Render device"),
    (
        "/dev/dri/renderD128 disponível",
        "/dev/dri/renderD128 available",
    ),
    (
        "/dev/dri/renderD128 indisponível no host",
        "/dev/dri/renderD128 unavailable on the host",
    ),
    ("vulkaninfo detectou RADV", "vulkaninfo detected RADV"),
    (
        "Vulkan RADV não detectado (vulkaninfo --summary)",
        "Vulkan RADV not detected (vulkaninfo --summary)",
    ),
    ("pkexec disponível no host", "pkexec available on the host"),
    (
        "Polkit/pkexec não encontrado no host",
        "Polkit/pkexec not found on the host",
    ),
    ("systemd de usuário", "User systemd"),
    (
        "Sessão systemd de usuário disponível",
        "User systemd session available",
    ),
    (
        "Sessão systemd de usuário indisponível",
        "User systemd session unavailable",
    ),
    ("Espaço em disco", "Disk space"),
    (
        "{} GiB livres na pasta inicial",
        "{} GiB free in the home folder",
    ),
    (
        "Menos de 1 GiB livre na pasta inicial ({} GiB)",
        "Less than 1 GiB free in the home folder ({} GiB)",
    ),
    (
        "Menos de 4 GiB livres ({} GiB); a instalação dos ports pode ficar sem espaço",
        "Less than 4 GiB free ({} GiB); port installation may run out of space",
    ),
    ("Comandos do host", "Host commands"),
    (
        "Ferramentas obrigatórias do host presentes",
        "Required host tools present",
    ),
    (
        "{} comando(s) ausente(s) no host",
        "{} missing host command(s)",
    ),
    ("{} (ausente)", "{} (missing)"),
    (
        "{} (instalado {}, requerido >= {})",
        "{} (installed {}, required >= {})",
    ),
    ("Bibliotecas (pkg-config)", "Libraries (pkg-config)"),
    (
        "Todas as bibliotecas mínimas encontradas",
        "All minimum libraries found",
    ),
    (
        "{} biblioteca(s)/versão(ões) ausente(s)",
        "{} missing library(ies)/version(s)",
    ),
    ("Pacotes da distro", "Distro packages"),
    (
        "Todos os grupos lógicos do Fusion estão instalados",
        "All Fusion logical groups are installed",
    ),
    (
        "{} pacote(s) ausente(s) no catálogo do Fusion",
        "{} missing package(s) in the Fusion catalog",
    ),
    (
        "Falha ao consultar GPU AMD: {}",
        "Failed to query AMD GPU: {}",
    ),
    (
        "Falha ao consultar /dev/dri: {}",
        "Failed to query /dev/dri: {}",
    ),
    (
        "Falha ao consultar espaço livre: {}",
        "Failed to query free space: {}",
    ),
    ("Atualizações", "Updates"),
    ("Versão atual: {}", "Current version: {}"),
    ("Atualizar automaticamente", "Update automatically"),
    (
        "Quando ligado, o Sen614 verifica o GitHub Releases ao abrir e instala atualizações em segundo plano.",
        "When enabled, Sen614 checks GitHub Releases on startup and installs updates in the background.",
    ),
    (
        "A instalação automática funciona apenas na versão Flatpak. Fora dela, baixe o novo arquivo no GitHub Releases.",
        "Automatic installation only works in the Flatpak version. Outside it, download the new file from GitHub Releases.",
    ),
    ("Nova versão disponível: {}", "New version available: {}"),
    ("Atualizar agora", "Update now"),
    ("Reiniciar agora", "Restart now"),
    ("Verificar atualização agora", "Check for updates now"),
    ("Verificando atualizações…", "Checking for updates…"),
    ("Baixando atualização…", "Downloading update…"),
    ("Baixando atualização {}…", "Downloading update {}…"),
    (
        "Você está na versão mais recente.",
        "You are on the latest version.",
    ),
    (
        "Atualização instalada. Reinicie o Sen614.",
        "Update installed. Restart Sen614.",
    ),
    ("Atualização disponível: {}", "Update available: {}"),
    (
        "Instalando atualização via Flatpak…",
        "Installing update via Flatpak…",
    ),
    ("Erro ao reiniciar: {}", "Error restarting: {}"),
    (
        "Falha ao salvar a preferência: {}",
        "Failed to save preference: {}",
    ),
    ("Faltam dependências", "Missing dependencies"),
    ("Tudo pronto", "All set"),
    ("Faltam: {}", "Missing: {}"),
    (
        "Não foi possível verificar as dependências nesta distro.",
        "Could not check dependencies on this distro.",
    ),
    (
        "Instalar dependências faltantes",
        "Install missing dependencies",
    ),
    ("Verificar dependências", "Check dependencies"),
    ("Instalando dependências…", "Installing dependencies…"),
    (
        "Dependências instaladas. Tudo pronto.",
        "Dependencies installed. All set.",
    ),
    (
        "Instale o PengVIn antes de abrir",
        "Install PengVIn before opening",
    ),
    ("Instalar PengVIn", "Install PengVIn"),
    ("Abrir PengVIn", "Open PengVIn"),
    ("Instalar {}", "Install {}"),
    ("Abrir {}", "Open {}"),
    ("Instalado", "Installed"),
    (
        "Instalador de ports com launchers próprios",
        "Installer for ports with their own launchers",
    ),
    (
        "O Sen614 baixa as dependências e instala a versão original. Build, atualizações, saves, gráficos e execução ficam com o launcher do próprio port.",
        "Sen614 downloads dependencies and installs the original version. Building, updates, saves, graphics and execution stay with the port's own launcher.",
    ),
    (
        "Cada port cuida da própria execução e atualização pelo launcher oficial.",
        "Each port handles its own execution and updates through its official launcher.",
    ),
    (
        "Os detalhes da instalação aparecem aqui.",
        "Installation details appear here.",
    ),
    ("Log copiado.", "Log copied."),
    (
        "Autorize a instalação do que falta.",
        "Authorize installing what is missing.",
    ),
    (
        "A varredura encontrou apenas os itens abaixo. O sistema pedirá sua senha (Polkit) para instalar pacotes:",
        "The scan found only the items below. The system will ask for your password (Polkit) to install packages:",
    ),
    (
        "Ferramentas baixadas pelo Sen614",
        "Tools downloaded by Sen614",
    ),
    ("Pacotes necessários", "Required packages"),
    (
        "O sistema pedirá sua senha (Polkit) para instalar os pacotes abaixo:",
        "The system will ask for your password (Polkit) to install the packages below:",
    ),
    ("Verificando dependências…", "Checking dependencies…"),
    (
        "Instalando dependências e o PengVIn…",
        "Installing dependencies and PengVIn…",
    ),
    ("Launcher do port aberto.", "Port launcher opened."),
    (
        "Aguarde a operação terminar antes de fechar.",
        "Wait for the operation to finish before closing.",
    ),
    (
        "O Sen614 baixa as dependências e instala a versão original.",
        "Sen614 downloads dependencies and installs the original version.",
    ),
    (
        "Diretório de exportação do log não é privado",
        "The log export directory is not private",
    ),
    (
        "Falha ao acessar o arquivo temporário do log",
        "Failed to access the temporary log file",
    ),
    (
        "Fonte e chave pública configuradas localmente",
        "Source and public key configured locally",
    ),
    (
        "Revisão {} | atualização disponível: {} | commit {}",
        "Revision {} | update available: {} | commit {}",
    ),
    ("Versão restaurada: {}", "Version restored: {}"),
    (
        "Ativa: {}\nAnterior: {}\nMaior revisão aceita: {}",
        "Current: {}\nPrevious: {}\nHighest accepted revision: {}",
    ),
    (
        "Arquivos básicos validados. TitleId: {:08X}",
        "Basic files validated. TitleId: {:08X}",
    ),
    (
        "Execução encerrada com código {:?}; consulte {}",
        "Process exited with code {:?}; see {}",
    ),
    (
        "Selecione e confirme a pasta do jogo antes de salvar preferências.",
        "Select and confirm the game folder before saving preferences.",
    ),
    (
        "Falha ao preparar arquivo de log",
        "Failed to prepare the log file",
    ),
    (
        "Não foi possível copiar o log: {error}",
        "Could not copy the log: {error}",
    ),
    (
        "Obrigado pelo apoio! Não mostraremos mais o aviso.",
        "Thank you for your support! This reminder will no longer appear.",
    ),
    (
        "Aguarde a operação ou encerre o jogo antes de fechar.",
        "Wait for the operation to finish or close the game before exiting.",
    ),
    ("Desligado", "Off"),
    ("Padrão", "Default"),
    ("Aprendizado de máquina", "Machine learning"),
    (
        "{program} terminou com código {code:?}; detalhes em {log}",
        "{program} exited with code {code:?}; details in {log}",
    ),
    (
        "Não foi possível acessar {path}: {source}",
        "Could not access {path}: {source}",
    ),
    (
        "A configuração TOML é inválida: {0}",
        "The TOML configuration is invalid: {0}",
    ),
    (
        "Não foi possível serializar a configuração: {0}",
        "Could not serialize the configuration: {0}",
    ),
    (
        "Versão de configuração {found} não suportada; esperada: {expected}",
        "Configuration version {found} is unsupported; expected: {expected}",
    ),
    (
        "A pasta do jogo deve ser um caminho absoluto",
        "The game folder must be an absolute path",
    ),
    (
        "O arquivo de configuração excede o limite de {0} bytes",
        "The configuration file exceeds the limit of {0} bytes",
    ),
    (
        "Já existe uma operação em andamento: {0:?}",
        "An operation is already in progress: {0:?}",
    ),
    (
        "A instalação precisa estar pronta antes de {0:?}",
        "The installation must be ready before {0:?}",
    ),
    (
        "O resultado de {0:?} não corresponde à operação em andamento",
        "The result of {0:?} does not match the current operation",
    ),
    ("Console", "Console"),
    ("Resolução de saída", "Output resolution"),
    ("Distância de detalhes", "Detail distance"),
    ("Resolução das sombras", "Shadow resolution"),
    ("Qualidade volumétrica", "Volumetric quality"),
    ("Qualidade das árvores", "Tree quality"),
    (
        "Opção não suportada: {key}={value}",
        "Unsupported option: {key}={value}",
    ),
    ("Índice de perfis inválido", "Invalid profile index"),
    (
        "Nome de perfil inválido ou limite atingido",
        "Invalid profile name or limit reached",
    ),
    ("Nome de perfil inválido", "Invalid profile name"),
    ("Perfil não encontrado", "Profile not found"),
    (
        "Este perfil só pode ser modificado no port de origem",
        "This profile can only be changed in its original port",
    ),
    (
        "Perfil sem opções compatíveis com este port",
        "This profile has no options compatible with this port",
    ),
    ("Mínimo", "Minimum"),
    ("Médio", "Medium"),
    ("Alto", "High"),
    (
        "Series S requer geração de quadros desligada, FSR 4 desativado e saída de até 1920x1080",
        "Series S requires frame generation and FSR 4 to be off, with output up to 1920x1080",
    ),
    (
        "Esquema de confiança não suportado",
        "Unsupported trust schema",
    ),
    (
        "Chave pública Ed25519 deve ter 64 caracteres hexadecimais minúsculos",
        "The Ed25519 public key must contain 64 lowercase hexadecimal characters",
    ),
    (
        "URL do manifesto GitHub inválida",
        "Invalid GitHub manifest URL",
    ),
    (
        "Esquema, revisão ou origem do manifesto inválidos",
        "Invalid manifest schema, revision or origin",
    ),
    (
        "Validade do manifesto deve ser de até 31 dias",
        "The manifest validity period must be at most 31 days",
    ),
    (
        "Manifesto expirado ou emitido no futuro; confira o relógio",
        "The manifest has expired or was issued in the future; check the clock",
    ),
    ("Lista de versões inválida", "Invalid version list"),
    (
        "Commit ou sequência inválido/duplicado",
        "Invalid or duplicate commit or sequence",
    ),
    (
        "Versão requer um perfil ainda não suportado pelo launcher",
        "This version requires a profile the launcher does not support yet",
    ),
    ("Hashes de scripts inválidos", "Invalid script hashes"),
    ("Pasta de save inválida", "Invalid save folder"),
    (
        "O caminho do port deve ser absoluto e válido",
        "The port path must be absolute and valid",
    ),
    ("Instalar", "Install"),
    ("Silenciar", "Mute"),
    (
        "LarpCity RC.4 já instalado",
        "LarpCity RC.4 is already installed",
    ),
    (
        "LarpCity RC.4 instalado. Use Jogar para iniciar.",
        "LarpCity RC.4 is installed. Select Play to start.",
    ),
    (
        "Verificando o pacote Linux FULL oficial do LarpCity",
        "Verifying the official LarpCity Linux FULL package",
    ),
    (
        "Copiando os saves e ajustes existentes do piloto LarpCity",
        "Copying the existing LarpCity pilot saves and settings",
    ),
    (
        "A instalação do LarpCity requer pelo menos 1 GiB livre",
        "LarpCity requires at least 1 GiB of free space to install",
    ),
    ("Ajustes gráficos no F10", "Graphics settings on F10"),
    ("Atualizar para versão estável", "Update stable version"),
    ("Atualizar para versão de teste", "Update test version"),
    ("Runtime gráfico", "Graphics runtime"),
    ("Usar RADV do Xmem", "Use Xmem RADV"),
    ("Restaurar RADV anterior", "Restore previous RADV"),
    ("Verificar GE-Proton", "Check GE-Proton"),
    ("Restaurar GE-Proton anterior", "Restore previous GE-Proton"),
    ("Marcar combinação funcional", "Mark working combination"),
    (
        "Restaurar combinação funcional",
        "Restore working combination",
    ),
    ("Acompanhar o RADV do Xmem", "Follow Xmem RADV"),
    (
        "Parar de acompanhar o RADV do Xmem",
        "Stop following Xmem RADV",
    ),
    (
        "Aplicar esta atualização ao port selecionado?",
        "Apply this update to the selected port?",
    ),
    ("Versão em uso", "Current version"),
    ("Versão disponível", "Available version"),
    (
        "Selecionar instalação do LarpCity",
        "Select LarpCity installation",
    ),
    (
        "Selecionar pasta de save do LarpCity",
        "Select LarpCity save folder",
    ),
    ("LARPCITY / INSTALAÇÃO", "LARPCITY / INSTALLATION"),
    (
        "Já tem o LarpCity instalado?",
        "Already have LarpCity installed?",
    ),
    (
        "Pasta da instalação do LarpCity",
        "LarpCity installation folder",
    ),
    (
        "Instalação do LarpCity selecionada.",
        "LarpCity installation selected.",
    ),
    (
        "Save do LarpCity selecionado para o próximo início.",
        "LarpCity save selected for the next launch.",
    ),
    (
        "Selecione a pasta LarpCity para Linux/Proton que contém bin/larp.exe e bin/fsr.",
        "Select the Linux/Proton LarpCity folder containing bin/larp.exe and bin/fsr.",
    ),
    (
        "Escolha a pasta data do LarpCity, a pasta com o ID do jogo ou sua pasta saves. Preserve as pastas de usuário, contêineres, manifest e arquivos de dados.",
        "Choose the LarpCity data folder, the folder with the game ID, or its saves folder. Preserve the user folders, containers, manifest, and data files.",
    ),
    ("BIBLIOTECA  /  LARPCITY", "LIBRARY  /  LARPCITY"),
    (
        "LarpCity RC.4 · Ajustes gráficos no F10",
        "LarpCity RC.4 · Graphics settings on F10",
    ),
    (
        "Instale o LarpCity antes de jogar",
        "Install LarpCity before playing",
    ),
    ("BIBLIOTECA  /  XMEM", "LIBRARY  /  XMEM"),
    (
        "Instalação gerenciada pelo launcher",
        "Installation managed by the launcher",
    ),
    ("Procurar", "Browse"),
    ("Confirmar", "Confirm"),
    ("Alterar…", "Change…"),
    (
        "Se o Fedora bloquear o SSD, abra e desbloqueie o disco no gerenciador de arquivos antes de confirmar a pasta.",
        "If Fedora locks the SSD, open and unlock the drive in the file manager before confirming the folder.",
    ),
    (
        "selecione sua copia do jogo que você fez do seu xbox para backup pessoal de maneira 100% legal",
        "Select the game copy you made from your Xbox for a lawful personal backup",
    ),
    ("Jogar", "Play"),
    ("Ajustar configurações", "Adjust settings"),
    (
        "Autorizar pacotes ausentes (o sistema pedirá autenticação)",
        "Allow missing packages to be installed (system authentication required)",
    ),
    (
        "Copiar log de diagnóstico (.txt)",
        "Copy diagnostic log (.txt)",
    ),
    ("Atividade", "Activity"),
    ("Encerrar preparação", "Stop preparation"),
    ("Selecionado", "Selected"),
    (
        "Selecione um port para ver suas opções.",
        "Select a port to see its options.",
    ),
    (
        "Se o Launcher Sen614 está ajudando você, deixe uma estrela no repositório oficial do projeto no GitHub.",
        "If Launcher Sen614 is helping you, support the project with a star on GitHub.",
    ),
    (
        "Este aviso aparece ao abrir o launcher e só para quando você clicar em \"Já dei uma estrela\".",
        "This reminder appears when the launcher opens and stops after you click \"I already starred it\".",
    ),
    ("Já dei uma estrela", "I already starred it"),
    ("Depois", "Later"),
    ("Copiar log", "Copy log"),
    ("Aguardando saída do jogo…", "Waiting for game output…"),
    (
        "Selecionar instalação do xmem",
        "Select the XMEM installation",
    ),
    ("Seleção cancelada", "Selection canceled"),
    ("Falha no seletor de pasta", "Folder picker failed"),
    (
        "Falha ao validar a instalação",
        "Failed to validate the installation",
    ),
    (
        "Instalação manual selecionada. O launcher não reinstalará seus componentes ao jogar.",
        "Manual installation selected. The launcher will use it to run the game.",
    ),
    (
        "Instalação não selecionada: {e}",
        "Installation not selected: {e}",
    ),
    (
        "Selecionar pasta de save do XMEM",
        "Select an XMEM save folder",
    ),
    (
        "Selecione primeiro a pasta do jogo na tela do port",
        "Select the game folder on the port screen first",
    ),
    (
        "Save selecionado. O jogo lerá e gravará nessa pasta no próximo início.",
        "Save selected. The game will read and write to this folder the next time it starts.",
    ),
    (
        "Save não selecionado: {error}",
        "Save not selected: {error}",
    ),
    ("Licenças", "Licenses"),
    (
        "Diretório de log com proprietário ou permissões inseguros",
        "Log directory has unsafe ownership or permissions",
    ),
    (
        "Arquivo de log não pode ser um link simbólico",
        "Log file cannot be a symbolic link",
    ),
    (
        "O arquivo de log tem tipo, proprietário, permissões ou links inseguros",
        "The log file has an unsafe type, ownership, permissions or links",
    ),
    ("Ler avisos completos", "Read complete notices"),
    ("Anterior", "Previous"),
    ("Próxima", "Next"),
    ("Página {} de {}", "Page {} of {}"),
    ("Sobre", "About"),
    ("Licença do aplicativo", "Application license"),
    ("Avisos de autoria", "Attribution notices"),
    (
        "Licenças e créditos de terceiros",
        "Third-party licenses and credits",
    ),
    ("Termos de uso", "Terms of use"),
    ("Aviso legal", "Legal disclaimer"),
    (
        "Launcher independente de código aberto",
        "Independent open-source launcher",
    ),
    (
        "Aplicável ao código original do Sen614. Componentes de terceiros mantêm suas próprias licenças.",
        "Applies to original Sen614 code. Third-party components retain their own licenses.",
    ),
    ("Consultar licença", "Read license"),
    ("Página oficial da Apache 2.0", "Official Apache 2.0 page"),
    ("Créditos musicais", "Music credits"),
    (
        "Artista • Alex McCulloch (Pro Sensory)",
        "Artist • Alex McCulloch (Pro Sensory)",
    ),
    (
        "Licença • CC0 1.0 Universal (CC0-1.0)",
        "License • CC0 1.0 Universal (CC0-1.0)",
    ),
    ("Página original da música", "Original music page"),
    ("Consultar CC0 1.0", "Read CC0 1.0"),
    ("Componentes de terceiros", "Third-party components"),
    (
        "Inclui dependências Rust, fontes e presets de configuração do VIctory-xmem, preservados sob suas licenças de origem.",
        "Includes Rust dependencies, fonts and VIctory-xmem configuration presets, retained under their original licenses.",
    ),
    ("Informações legais", "Legal information"),
    (
        "O texto oficial da Apache 2.0 é apresentado em inglês.",
        "The official Apache 2.0 text is presented in English.",
    ),
    ("XMEM / INSTALAÇÃO", "XMEM / INSTALLATION"),
    ("Já tem o xmem instalado?", "Already have XMEM installed?"),
    (
        "Selecione a pasta da instalação do port que contém run.sh. Esta opção é para adicionar uma instalação manualmente; não é a pasta dos arquivos do jogo.",
        "Select the port installation folder containing run.sh to add an existing installation.",
    ),
    ("Pasta da instalação do xmem", "XMEM installation folder"),
    (
        "Pasta ativa de dados do save: {}",
        "Active save data folder: {}",
    ),
    ("Já tem um save do jogo?", "Already have a game save?"),
    (
        "Escolha a pasta data, a pasta com o ID do jogo ou sua pasta saves. Mantenha a estrutura original do XMEM com as pastas de usuário, contêineres e arquivos de dados.",
        "Choose the data folder, the game ID folder or its saves folder. Keep the original XMEM structure with user folders, containers and data files.",
    ),
    (
        "O jogo passará a ler e gravar diretamente nessa pasta.",
        "The game will read and write directly to this folder.",
    ),
    (
        "Para baixar e instalar automaticamente, volte à tela do port e use Instalar.",
        "To download and install automatically, return to the port screen and select Install.",
    ),
    ("Operação em andamento…", "Operation in progress…"),
    ("Selecionar pasta do jogo", "Select the game folder"),
    (
        "Remover somente o executável do port selecionado? Dependências, extras, código-fonte, caches, jogo e saves serão preservados.",
        "Remove only the executable of the selected port? Dependencies, extras, source code, caches, the game and saves will be preserved.",
    ),
    ("Desinstalação cancelada", "Uninstall canceled"),
    (
        "Port desinstalado. Dependências, extras, jogo e saves preservados.",
        "Port uninstalled. Dependencies, extras, the game and saves preserved.",
    ),
    (
        "Port reinstalado. Dependências e extras preservados.",
        "Port reinstalled. Dependencies and extras preserved.",
    ),
    ("Jogo encerrado pelo usuário.", "Game closed by the user."),
    (
        "Operação cancelada pelo usuário.",
        "Operation canceled by the user.",
    ),
    (
        "Encerrado inesperadamente (código {:?}). Log: {}",
        "Unexpected exit (code {:?}). Log: {}",
    ),
    ("Versão ativa: {}", "Active version: {}"),
    (
        "Configurações salvas para VIctory-xmem. Aplicadas no próximo início do jogo.",
        "VIctory-xmem settings saved. Applied the next time the game starts.",
    ),
    ("Padrão do port", "Port default"),
    (
        "Clique em Confirmar exclusão para remover o perfil.",
        "Click Confirm deletion to remove the profile.",
    ),
    ("XMEM / CONFIGURAÇÕES", "XMEM / SETTINGS"),
    (
        "Escolha um preset ou ajuste só o que precisa. Vale no próximo início do jogo.",
        "Choose a preset or adjust individual settings. Changes apply the next time the game starts.",
    ),
    ("Avançado", "Advanced"),
    ("PRESET RÁPIDO", "QUICK PRESET"),
    (
        "Trocar o preset redefine os ajustes manuais e desliga a geração de quadros.",
        "Changing the preset resets manual adjustments and turns off frame generation.",
    ),
    (
        "Personalizado: há ajustes manuais sobre o preset selecionado.",
        "Custom: manual adjustments override the selected preset.",
    ),
    ("IMAGEM", "IMAGE"),
    (
        "Series X oferece mais detalhe; Series S usa menos memória.",
        "Series X offers more detail; Series S uses less memory.",
    ),
    ("Resolução", "Resolution"),
    (
        "Reconstrução da imagem na resolução de saída.",
        "Reconstructs the image at the output resolution.",
    ),
    ("EXECUÇÃO", "RUNTIME"),
    ("Vídeos de abertura", "Intro videos"),
    (
        "Escolha quais vídeos pular ao iniciar.",
        "Choose which videos to skip at startup.",
    ),
    (
        "Reaproveita o cache; a primeira preparação pode levar alguns minutos.",
        "Reuses the cache; initial preparation may take a few minutes.",
    ),
    (
        "Memória reservada para o sistema e outros programas.",
        "Memory reserved for the system and other applications.",
    ),
    ("Desativa o áudio do jogo.", "Mutes the game's audio."),
    ("Instale o MangoHud", "Install MangoHud"),
    (
        "Sempre no canto superior direito. O atalho segue a configuração do MangoHud.",
        "Always in the upper-right corner. The shortcut follows your MangoHud settings.",
    ),
    (
        "Disponível no perfil Series X.",
        "Available with the Series X profile.",
    ),
    ("Indisponível no Series S", "Unavailable on Series S"),
    ("Geração de quadros", "Frame generation"),
    ("Desligado no Series S", "Off on Series S"),
    ("Padrão (FSR 3)", "Standard (FSR 3)"),
    ("ML (hardware compatível)", "ML (compatible hardware)"),
    (
        "Opções adicionais do port. Os ajustes essenciais ficam na primeira aba.",
        "Additional port options. Essential settings are on the first tab.",
    ),
    ("Atualizar", "Update"),
    ("Confirmar exclusão", "Confirm deletion"),
    ("Excluir", "Delete"),
    (
        "Reutilize seus ajustes. Só o port de origem pode editar ou excluir o perfil salvo.",
        "Reuse your settings. Saved profiles can be edited or deleted in their original port.",
    ),
    ("Automático", "Automatic"),
    ("Pular introduções", "Skip intros"),
    ("Ligado", "On"),
    (
        "Commit deve conter 40 dígitos hexadecimais",
        "The commit must contain 40 hexadecimal digits",
    ),
    (
        "Destino Git não está vazio",
        "The Git destination is not empty",
    ),
    (
        "Repositório existente sem origem: preservado",
        "Existing repository has no origin; preserved",
    ),
    (
        "Checkout com alterações locais; preservado",
        "Checkout has local changes; preserved",
    ),
    (
        "Não foi possível reservar um arquivo temporário de configuração",
        "Could not reserve a temporary configuration file",
    ),
    (
        "Não foi possível criar diretório temporário privado",
        "Could not create a private temporary directory",
    ),
    ("SHA-256 indisponível", "SHA-256 unavailable"),
    (
        "Manifesto recusado: assinatura inválida ou OpenSSL sem suporte Ed25519",
        "Manifest rejected: invalid signature or OpenSSL lacks Ed25519 support",
    ),
    (
        "A pasta do jogo precisa ser UTF-8",
        "The game folder must be UTF-8",
    ),
    (
        "Caminho incompatível com o mapeamento Wine",
        "Path is incompatible with Wine mapping",
    ),
    ("Executável sem cabeçalho PE", "Executable has no PE header"),
    (
        "A unidade da pasta do jogo está indisponível. O SSD pode estar bloqueado por senha, desmontado ou desconectado. Abra o disco no gerenciador de arquivos, desbloqueie-o se solicitado e tente novamente. Se a pasta mudou, selecione-a novamente.",
        "The drive containing the game folder is unavailable. The SSD may be password-locked, unmounted or disconnected. Open the drive in the file manager, unlock it if prompted and try again. If the folder has moved, select it again.",
    ),
    ("Executável não é PE x86-64", "Executable is not PE x86-64"),
    (
        "Arquivo ausente ou ambíguo: {name}",
        "Missing or ambiguous file: {name}",
    ),
    ("Manifesto XML inválido: {e}", "Invalid XML manifest: {e}"),
    (
        "CDATA não é aceito no TitleId ou fora da raiz",
        "CDATA is not accepted in TitleId or outside the root",
    ),
    (
        "DTD não é aceito no manifesto",
        "DTD is not accepted in the manifest",
    ),
    (
        "Manifesto incompleto ou TitleId inválido",
        "Incomplete manifest or invalid TitleId",
    ),
    ("TitleId inválido", "Invalid TitleId"),
    ("TitleId zero não é aceito", "TitleId cannot be zero"),
    ("{program}: saída {:?}", "{program}: exit code {:?}"),
    (
        "{program}: saída não UTF-8",
        "{program}: output is not UTF-8",
    ),
    (
        "Outra instalação está em andamento",
        "Another installation is in progress",
    ),
    (
        "Execute o launcher como usuário comum, sem sudo",
        "Run the launcher as a regular user, without sudo",
    ),
    ("Hash inválido", "Invalid hash"),
    (
        "Destino de download inválido",
        "Invalid download destination",
    ),
    (
        "Download parcial não pode ser um link simbólico",
        "The partial download cannot be a symbolic link",
    ),
    ("Endereço de download inválido", "Invalid download address"),
    (
        "Resposta de atualização excede limite",
        "Update response exceeds the limit",
    ),
    (
        "Caminho de log sem diretório pai",
        "Log path has no parent directory",
    ),
    ("Nome de arquivo de log inválido", "Invalid log filename"),
    (
        "Não foi possível reservar nome único para compactação do log",
        "Could not reserve a unique filename for log compression",
    ),
    (
        "Falha ao compactar o log da sessão com xz",
        "Failed to compress the session log with xz",
    ),
    (
        "Falha na verificação de integridade do log compactado",
        "Compressed log integrity check failed",
    ),
    (
        "[Sessão anterior à atualização: copiando o histórico ainda disponível.]\n",
        "[Session from before the update: copying the available history.]\n",
    ),
    (
        "Destino de log sem diretório pai",
        "Log destination has no parent directory",
    ),
    (
        "Compactação do log em andamento. Tente novamente em instantes.",
        "Log compression is in progress. Try again shortly.",
    ),
    (
        "Instalação de pacotes requer autorização explícita",
        "Installing packages requires explicit authorization",
    ),
    ("Lista de pacotes inválida", "Invalid package list"),
    ("Ferramenta ausente: {tool}", "Missing tool: {tool}"),
    ("Pasta do port ausente", "Port folder is missing"),
    (
        "Encerre o jogo e a preparação antes de gerenciar o port",
        "Close the game and preparation before managing the port",
    ),
    (
        "Diretório do executável contém link simbólico",
        "The executable directory contains a symbolic link",
    ),
    (
        "Executável do port não é um arquivo regular",
        "The port executable is not a regular file",
    ),
    (
        "Removendo somente o executável do port",
        "Removing the port executable",
    ),
    (
        "Existe uma reinstalação interrompida; preserve victory.exe.launcher-previous e revise o log",
        "A reinstall was interrupted; preserve victory.exe.launcher-previous and review the log",
    ),
    (
        "Reconstruindo somente o port com as dependências existentes",
        "Rebuilding the port with existing dependencies",
    ),
    ("HOME ausente", "HOME is missing"),
    ("Nenhuma operação selecionada", "No operation selected"),
    (
        "Instalação não pertence ao launcher",
        "The installation does not belong to the launcher",
    ),
    ("Selecione a pasta do jogo", "Select the game folder"),
    (
        "Uma sessão xmem já está ativa",
        "An XMEM session is already active",
    ),
    (
        "Operação cancelada antes do início",
        "Operation canceled before starting",
    ),
    (
        "run.conf contém instrução não suportada",
        "run.conf contains an unsupported instruction",
    ),
    (
        "run.conf deve conter somente configurações suportadas",
        "run.conf must contain supported settings only",
    ),
    (
        "Caminho contém barra incompatível com Wine",
        "The path contains a slash incompatible with Wine",
    ),
    ("Confirme a pasta do jogo", "Confirm the game folder"),
    (
        "GAME não encontrado na configuração funcional",
        "GAME was not found in the working configuration",
    ),
    (
        "A pasta selecionada deve coincidir com GAME da instalação funcional; a configuração original não será alterada",
        "The selected folder must match GAME in the existing installation's configuration",
    ),
    (
        "Já existe uma sessão xmem ativa",
        "An XMEM session is already active",
    ),
    ("Operação cancelada", "Operation canceled"),
    (
        "Fonte já configurada; substituição de chave/URL exige procedimento explícito de rotação",
        "The source is already configured; replacing the key or URL requires an explicit rotation procedure",
    ),
    (
        "Não é permitido criar outra confiança após registrar versões",
        "A new trust source cannot be created after registering versions",
    ),
    (
        "A versão aprovada já está instalada",
        "The approved version is already installed",
    ),
    (
        "Há dependências ausentes; autorize somente a instalação de pacotes do perfil local",
        "Dependencies are missing; authorize installation of packages from the local profile",
    ),
    (
        "Ainda existem dependências ausentes",
        "Dependencies are still missing",
    ),
    (
        "Versão anterior já preparada ativada",
        "Previously prepared version activated",
    ),
    (
        "Candidato já preparado tem identidade incompatível",
        "The prepared candidate has an incompatible identity",
    ),
    (
        "Versão preparada anteriormente ativada",
        "Previously prepared version activated",
    ),
    ("Preparando atualização: {step}", "Preparing update: {step}"),
    (
        "Atualização validada e ativada; versão anterior preservada",
        "Update validated and activated; previous version preserved",
    ),
    (
        "Nenhuma versão anterior disponível",
        "No previous version available",
    ),
    (
        "A versão {} está ativa, mas o registro no log falhou: {error}",
        "Version {} is active, but logging failed: {error}",
    ),
    (
        "Relógio do sistema anterior a 1970",
        "The system clock is before 1970",
    ),
    (
        "Instalação já possui histórico de versões; use atualização ou rollback",
        "The installation already has version history; use update or rollback",
    ),
    (
        "Existe uma sessão xmem ativa; encerre-a antes de instalar",
        "An XMEM session is active; close it before installing",
    ),
    (
        "Pacotes ausentes: {}. Autorize a instalação para continuar.",
        "Missing packages: {}. Authorize installation to continue.",
    ),
    ("Verificando dependências", "Checking dependencies"),
    (
        "Arquivo Proton contém caminho inesperado",
        "The Proton archive contains an unexpected path",
    ),
    ("Caminho Rust não UTF-8", "Rust path is not UTF-8"),
    ("Validando instalação", "Validating installation"),
    ("Instalação validada", "Installation validated"),
    (
        "Destino não está vazio e não pertence ao launcher",
        "The destination is not empty and does not belong to the launcher",
    ),
    (
        "Commit de versão local inválido",
        "Invalid local version commit",
    ),
    (
        "Versão sem aprovação assinada",
        "Version has no signed approval",
    ),
    (
        "Referência de aprovação inválida",
        "Invalid approval reference",
    ),
    (
        "Estado de versões incompatível",
        "Incompatible version state",
    ),
    (
        "Versões ativa e anterior duplicadas",
        "Current and previous versions are duplicated",
    ),
    (
        "Sequência local inconsistente",
        "Inconsistent local sequence",
    ),
    (
        "Histórico de aprovação inconsistente",
        "Inconsistent approval history",
    ),
    (
        "Conteúdo diferente para a mesma revisão do manifesto",
        "Different content for the same manifest revision",
    ),
    (
        "Manifesto tenta reduzir a sequência aprovada",
        "The manifest tries to lower the approved sequence",
    ),
    (
        "Sequência já aprovada não pode identificar outro commit",
        "An approved sequence cannot identify another commit",
    ),
    ("Versão já está ativa", "The version is already active"),
    (
        "A instalação inicial ainda não foi concluída",
        "The initial installation has not finished yet",
    ),
    (
        "Uma sessão xmem está ativa; encerre-a antes de atualizar ou restaurar",
        "An XMEM session is active; close it before updating or restoring",
    ),
    (
        "Consulta remota desativada: configure a URL do manifesto e a chave pública",
        "Remote checks are disabled: configure the manifest URL and public key",
    ),
    (
        "Identificador de manifesto inválido",
        "Invalid manifest identifier",
    ),
    (
        "Commit instalado divergente",
        "Installed commit does not match",
    ),
    (
        "Código do xmem contém alterações locais",
        "The XMEM code has local changes",
    ),
    (
        "Instalação inicial incompleta",
        "Initial installation is incomplete",
    ),
    (
        "Versão não consta na aprovação assinada",
        "The version is not listed in the signed approval",
    ),
    (
        "Preparação dessa versão ainda não foi concluída",
        "This version has not finished preparing yet",
    ),
    (
        "Identificador de backup do port inválido",
        "Invalid port backup identifier",
    ),
    ("Commit do port inválido", "Invalid port commit"),
    (
        "Operação do port interrompida. Use Restaurar anterior para recuperar a versão preservada",
        "The port operation was interrupted. Use Restore previous to recover the preserved version",
    ),
    ("Relógio inválido", "Invalid clock"),
    ("Commit do backup inválido", "Invalid backup commit"),
    (
        "Executável do backup corrompido",
        "The backup executable is corrupted",
    ),
    (
        "Execute o launcher como usuário comum",
        "Run the launcher as a regular user",
    ),
    (
        "Encerre o jogo e a preparação antes de atualizar ou restaurar",
        "Close the game and preparation before updating or restoring",
    ),
    (
        "Há uma operação interrompida. Use Restaurar anterior antes de atualizar",
        "An operation was interrupted. Use Restore previous before updating",
    ),
    (
        "O port selecionado não possui update.sh",
        "The selected port has no update.sh",
    ),
    (
        "Verificando atualizações do port selecionado",
        "Checking updates for the selected port",
    ),
    (
        "O port selecionado já está na versão mais recente.",
        "The selected port is already up to date.",
    ),
    (
        "Port selecionado atualizado. A versão anterior está disponível para restauração.",
        "Selected port updated. The previous version is available to restore.",
    ),
    (
        "A atualização falhou e a versão anterior foi recuperada. {error}",
        "The update failed and the previous version was recovered. {error}",
    ),
    (
        "A atualização falhou: {error}. O backup foi preservado, mas a recuperação falhou: {recovery}",
        "The update failed: {error}. The backup was preserved, but recovery failed: {recovery}",
    ),
    (
        "Recuperando a versão preservada antes da operação interrompida",
        "Recovering the version preserved before the interrupted operation",
    ),
    (
        "Operação interrompida recuperada. Port restaurado.",
        "Interrupted operation recovered. Port restored.",
    ),
    (
        "Nenhuma versão anterior disponível para este port",
        "No previous version is available for this port",
    ),
    (
        "Restaurando código e executável anteriores à última atualização",
        "Restoring the code and executable from before the last update",
    ),
    (
        "Port selecionado restaurado para a versão anterior à última atualização.",
        "Selected port restored to the version before the last update.",
    ),
    (
        "Caminho da pasta de save incompatível com Wine",
        "Save folder path is incompatible with Wine",
    ),
    (
        "Pasta de dados do save ausente",
        "Save data folder is missing",
    ),
    (
        "Selecione uma pasta data com {title}/saves/0009000000000001, a pasta {title} ou sua pasta saves",
        "Select a data folder containing {title}/saves/0009000000000001, the {title} folder or its saves folder",
    ),
    (
        "Nenhum save XMEM válido encontrado para este jogo. Preserve toda a estrutura da pasta saves, incluindo manifest e os arquivos de dados.",
        "No valid XMEM save was found for this game. Preserve the complete saves folder structure, including manifest and data files.",
    ),
    (
        "Arquivo .txt copiado para colar (Ctrl+V): {} ({bytes} bytes).",
        ".txt file copied for pasting (Ctrl+V): {} ({bytes} bytes).",
    ),
    (
        "Arquivo .txt salvo ({bytes} bytes). Caminho copiado: {path}",
        ".txt file saved ({bytes} bytes). Path copied: {path}",
    ),
    (
        "Solicitando encerramento do jogo…",
        "Requesting game shutdown…",
    ),
    ("Erro: {e}", "Error: {e}"),
    ("Ativar som", "Unmute"),
    ("Obrigado pelo apoio", "Thank you for your support"),
    ("Apoiar o projeto", "Support the project"),
    (
        "Ambiente existente selecionado",
        "Existing installation selected",
    ),
    ("Arquivos do jogo", "Game files"),
    ("Pasta com os arquivos do jogo", "Game files folder"),
    ("Reinstalar", "Reinstall"),
    ("Preparar shaders", "Prepare shaders"),
    ("Desinstalar", "Uninstall"),
    (
        "Preset {} · {} ajuste(s) manual(is)",
        "{} preset · {} manual adjustments",
    ),
    ("Verificar e atualizar", "Check and update"),
    ("Restaurar anterior", "Restore previous"),
    ("Copiando log…", "Copying log…"),
    ("Pasta dos logs", "Log folder"),
    ("Seus ports", "Your ports"),
    (
        "Use setas, mouse ou controle para escolher.",
        "Use arrow keys, mouse, or controller to choose.",
    ),
    (
        "Enter ou A abre ou instala o port.",
        "Enter or A opens or installs the port.",
    ),
    ("Configurar este port", "Configure this port"),
    ("Apoie o Launcher Sen614", "Support Launcher Sen614"),
    ("Dar uma estrela no GitHub", "Star on GitHub"),
    ("Fechando jogo…", "Closing game…"),
    ("Fechar jogo", "Close game"),
    ("Falha no seletor de save", "Save folder picker failed"),
    ("Falha ao validar o save", "Failed to validate the save"),
    ("Usar este save", "Use this save"),
    ("Pasta do save existente", "Existing save folder"),
    ("Iniciando jogo…", "Starting game…"),
    ("Desinstalar port", "Uninstall port"),
    ("Jogo encerrado.", "Game closed."),
    (
        "Ambiente existente: LauncherDoRafa/xmem · saves e runtime originais",
        "Existing installation: LauncherDoRafa/xmem · original saves and runtime",
    ),
    ("Selecione um perfil", "Select a profile"),
    (
        "Biblioteca de perfis atualizada.",
        "Profile library updated.",
    ),
    ("Erro: {error}", "Error: {error}"),
    ("Do seu jeito", "Make it yours"),
    ("Essenciais", "Essentials"),
    ("Meus perfis", "My profiles"),
    ("Salvar ajustes", "Save settings"),
    ("Prioriza desempenho", "Prioritize performance"),
    (
        "Equilibra detalhe e desempenho",
        "Balance detail and performance",
    ),
    ("Prioriza qualidade visual", "Prioritize visual quality"),
    (
        "Tamanho da imagem exibida na tela.",
        "Size of the image displayed on screen.",
    ),
    ("Tela cheia sem bordas", "Borderless fullscreen"),
    (
        "Ocupa a tela sem a moldura da janela.",
        "Fills the screen without window borders.",
    ),
    (
        "Desligar reduz o trabalho da GPU.",
        "Turning this off reduces GPU workload.",
    ),
    (
        "Preparar pipelines antes de abrir",
        "Prepare pipelines before launch",
    ),
    ("RAM para o restante do PC", "RAM for the rest of the PC"),
    ("Sem som", "Mute game audio"),
    (
        "FPS total verdadeiro + frame gen",
        "Total FPS including generated frames",
    ),
    (
        "Quadros adicionais; ML depende do hardware e do runtime.",
        "Additional frames; ML requires compatible hardware and runtime.",
    ),
    ("Ajustes detalhados", "Detailed settings"),
    (
        "Criado em {port} · somente leitura aqui",
        "Created in {port} · read-only here",
    ),
    ("Criado em {port}", "Created in {port}"),
    ("Nenhum perfil selecionado", "No profile selected"),
    ("Selecionar perfil", "Select profile"),
    ("Nome do perfil", "Profile name"),
    ("Salvar como novo", "Save as new"),
    ("Qualidade", "Quality"),
    ("Equilibrado", "Balanced"),
    ("Desempenho", "Performance"),
    ("Pular todos", "Skip all"),
    ("Qualidade do FSR", "FSR quality"),
    ("Intervalo entre quadros (ms)", "Frame interval (ms)"),
    (
        "RAM reservada ao sistema (MiB)",
        "RAM reserved for the system (MiB)",
    ),
    ("Limite de perfis excedido", "Profile limit exceeded"),
    ("Limite de identificadores", "Identifier limit reached"),
    ("Biblioteca muito grande", "Library is too large"),
    (
        "Biblioteca de perfis muito grande",
        "Profile library is too large",
    ),
    (
        "Manifesto deve usar HTTPS em raw.githubusercontent.com",
        "The manifest must use HTTPS on raw.githubusercontent.com",
    ),
    ("Manifesto excede 128 KiB", "The manifest exceeds 128 KiB"),
    (
        "Manifesto pede pacote fora do perfil local autorizado",
        "The manifest requests a package outside the authorized local profile",
    ),
    ("Origem Git divergente", "Git origin does not match"),
    ("Commit obtido divergente", "Fetched commit does not match"),
    (
        "Arquivo excede limite permitido",
        "The file exceeds the allowed limit",
    ),
    ("Arquivo deve ser UTF-8", "The file must be UTF-8"),
    ("Manifesto vazio", "The manifest is empty"),
    (
        "Assinatura Ed25519 deve ter 64 bytes",
        "The Ed25519 signature must contain 64 bytes",
    ),
    ("Falha interna no supervisor", "Internal supervisor failure"),
    ("Leitor de log interrompido", "Log reader interrupted"),
    ("Falha de acesso ao log", "Could not access the log"),
    ("shaders.rpf vazio", "shaders.rpf is empty"),
    (
        "Manifesto do jogo excede 128 KiB",
        "The game manifest exceeds 128 KiB",
    ),
    (
        "Raiz do manifesto deve ser Game",
        "The manifest root must be Game",
    ),
    (
        "TitleId deve conter somente texto hexadecimal",
        "TitleId must contain hexadecimal text only",
    ),
    (
        "Raiz vazia ou adicional no manifesto",
        "Empty or additional manifest root",
    ),
    (
        "TitleId vazio ou com elemento interno",
        "TitleId is empty or contains a nested element",
    ),
    (
        "Texto fora da raiz do manifesto",
        "Text outside the manifest root",
    ),
    (
        "TitleId deve ser hexadecimal literal",
        "TitleId must be a hexadecimal literal",
    ),
    (
        "Download recusado: hash divergente",
        "Download rejected: hash does not match",
    ),
    ("Download requer HTTPS", "Downloads require HTTPS"),
    (
        "Falha ao descompactar o log {}",
        "Failed to decompress log {}",
    ),
    (
        "Nenhum log de jogo encontrado para copiar",
        "No game log was found to copy",
    ),
    ("Nenhum processo iniciado", "No process started"),
    ("Arquivo excede 64 KiB: {}", "File exceeds 64 KiB: {}"),
    ("Caminho deve ser UTF-8", "The path must be UTF-8"),
    (
        "Consultando manifesto assinado",
        "Checking the signed manifest",
    ),
    (
        "Obtendo apenas o commit aprovado e reutilizando objetos Git",
        "Fetching the approved commit and reusing Git objects",
    ),
    (
        "Preparando GE-Proton verificado",
        "Preparing verified GE-Proton",
    ),
    ("Consultando a branch main", "Checking the main branch"),
    (
        "Obtendo o commit selecionado",
        "Fetching the selected commit",
    ),
    (
        "Instalar este commit da branch main do repositório?",
        "Install this commit from the repository’s main branch?",
    ),
    ("Commit em uso", "Current commit"),
    ("Commit da main", "Commit on main"),
    ("Atualização cancelada", "Update canceled"),
    (
        "A atualização pela main requer uma instalação gerenciada pelo launcher",
        "Updating from main requires an installation managed by the launcher",
    ),
    (
        "Não foi possível abrir a confirmação de atualização",
        "Could not open the update confirmation",
    ),
    (
        "Resposta inválida ao consultar a branch main",
        "Invalid response while checking the main branch",
    ),
    ("Obtendo commit aprovado", "Fetching the approved commit"),
    ("Preparando Rust 1.98.1", "Preparing Rust 1.98.1"),
    ("Preparando {step}", "Preparing {step}"),
    (
        "Componente divergente: {rel}",
        "Component does not match: {rel}",
    ),
    ("Manifesto antigo recusado", "Outdated manifest rejected"),
    ("Manifesto local corrompido", "Local manifest is corrupted"),
    (
        "Origem do checkout divergente",
        "Checkout origin does not match",
    ),
    (
        "Scripts divergem dos hashes assinados",
        "Scripts do not match their signed hashes",
    ),
    (
        "Atualizando e compilando o port selecionado com update.sh",
        "Updating and building the selected port with update.sh",
    ),
    ("Estado do port incompleto", "Incomplete port state"),
    (
        "Pasta de save precisa ser UTF-8",
        "The save folder must be UTF-8",
    ),
    (
        "Falha ao salvar o idioma: {error}",
        "Failed to save the language: {error}",
    ),
    ("Ports experimentais", "Experimental ports"),
    ("Fusion aberto.", "Fusion opened."),
    (
        "Não foi possível abrir o Fusion: {error}",
        "Could not open Fusion: {error}",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_roundtrip_and_old_configuration_defaults_to_portuguese() {
        let config = crate::config::FusionConfig::from_toml("schema_version = 1").unwrap();
        assert_eq!(config.language, Language::Portuguese);
        let mut config = config;
        config.language = Language::English;
        let encoded = config.to_toml().unwrap();
        assert_eq!(
            crate::config::FusionConfig::from_toml(&encoded)
                .unwrap()
                .language,
            Language::English
        );
    }

    #[test]
    fn english_covers_labels_and_dynamic_messages_preserving_paths() {
        assert_eq!(Language::English.translate("Pasta do jogo"), "Game folder");
        assert_eq!(
            Language::English.translate("Pasta do jogo validada (TitleId 7952987A)."),
            "Game folder validated (TitleId 7952987A)."
        );
        assert_eq!(
            Language::English.translate("Pasta de saves em uso: /tmp/Meu save/7952987A"),
            "Save folder in use: /tmp/Meu save/7952987A"
        );
        assert_eq!(
            Language::English.translate("Erro: Pasta do jogo"),
            "Error: Game folder"
        );
        assert_eq!(
            Language::Portuguese.translate("Jogar (Xmem)"),
            "Jogar (Xmem)"
        );
        assert_eq!(
            Language::English.translate("LARP_CACHE_DIR=Z:\\state\\cache"),
            "LARP_CACHE_DIR=Z:\\state\\cache"
        );
    }

    #[test]
    fn catalog_has_unique_sources_and_matching_dynamic_fields() {
        let mut sources = std::collections::HashSet::new();
        for (portuguese, english) in TRANSLATIONS {
            assert!(sources.insert(portuguese), "duplicate source {portuguese}");
            assert_eq!(
                pieces(portuguese).len(),
                pieces(english).len(),
                "{portuguese}"
            );
            assert!(!english.is_empty());
        }
    }
}
