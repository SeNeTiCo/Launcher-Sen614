use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use sen614_core::{
    error::{LauncherError, Result},
    services::{data_dir, host, processes},
};

use crate::config::{AppKind, effective_root};

#[derive(Debug, Clone)]
pub struct ManagedItem {
    pub id: String,
    pub app: AppKind,
    pub label_pt: &'static str,
    pub label_en: &'static str,
    pub description_pt: &'static str,
    pub description_en: &'static str,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub present: bool,
}

#[derive(Debug, Clone)]
pub struct TrashEntry {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct AppInventory {
    pub app: AppKind,
    pub root: PathBuf,
    pub free_bytes: u64,
    pub items: Vec<ManagedItem>,
    pub trash: Vec<TrashEntry>,
}

#[derive(Debug, Clone)]
pub struct Inventory {
    pub hermes: AppInventory,
    pub fusion: AppInventory,
    pub active_session: bool,
}

impl Inventory {
    pub fn find_item(&self, app: AppKind, id: &str) -> Option<&ManagedItem> {
        let section = match app {
            AppKind::Hermes => &self.hermes,
            AppKind::Fusion => &self.fusion,
        };
        section.items.iter().find(|item| item.id == id)
    }
}

pub fn active_xmem_session() -> bool {
    processes::output(host::command("/usr/bin/systemctl").args([
        "--user",
        "list-units",
        "--state=active",
        "--no-legend",
        "um-*.scope",
    ]))
    .map(|out| !out.trim().is_empty())
    .unwrap_or(false)
}

fn dir_has_payload(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    if path.is_file() {
        return true;
    }
    fs::read_dir(path)
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}

fn item(
    app: AppKind,
    id: &str,
    label_pt: &'static str,
    label_en: &'static str,
    description_pt: &'static str,
    description_en: &'static str,
    path: PathBuf,
) -> ManagedItem {
    let present = dir_has_payload(&path);
    let size_bytes = if present {
        data_dir::directory_size(&path)
    } else {
        0
    };
    ManagedItem {
        id: id.into(),
        app,
        label_pt,
        label_en,
        description_pt,
        description_en,
        path,
        size_bytes,
        present,
    }
}

fn trash_dir(root: &Path) -> PathBuf {
    root.join(".trash")
}

fn trash_entries(root: &Path) -> Vec<TrashEntry> {
    let dir = trash_dir(root);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let size_bytes = data_dir::directory_size(&path);
        list.push(TrashEntry {
            name,
            path,
            size_bytes,
        });
    }
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

fn root_info(app: AppKind) -> AppInventory {
    let root = effective_root(app);
    let free_bytes = data_dir::free_bytes(&root).unwrap_or(0);
    let items = match app {
        AppKind::Hermes => vec![
            item(
                app,
                "hermes_tools",
                "Ferramentas (Radicle/Rustup)",
                "Tools (Radicle/Rustup)",
                "Binários auxiliares gerenciados pelo Hermes.",
                "Helper binaries managed by Hermes.",
                root.join("tools"),
            ),
            item(
                app,
                "hermes_toolchains",
                "Toolchains Rust",
                "Rust toolchains",
                "Compiladores Rust isolados usados no build de ports.",
                "Isolated Rust toolchains used for port builds.",
                root.join("toolchains"),
            ),
            item(
                app,
                "hermes_radicle",
                "Armazenamento Radicle",
                "Radicle storage",
                "Identidade e repositório sincronizado do PengVIn.",
                "Radicle identity and synced PengVIn repository.",
                root.join("radicle"),
            ),
            item(
                app,
                "hermes_pengvin_src",
                "Código-fonte do PengVIn",
                "PengVIn source checkout",
                "Cópia baixada pelo gerenciador. O launcher oficial em ~/.local/share/PengVIn não é apagado.",
                "Copy downloaded by the manager. The official launcher in ~/.local/share/PengVIn is not deleted.",
                root.join("ports/pengvin"),
            ),
            item(
                app,
                "hermes_downloads",
                "Downloads do Hermes",
                "Hermes downloads",
                "Arquivos temporários de download.",
                "Cached download archives.",
                root.join("downloads"),
            ),
        ],
        AppKind::Fusion => vec![
            item(
                app,
                "fusion_runtime",
                "Runtime compartilhado (Proton/RADV)",
                "Shared runtime (Proton/RADV)",
                "GE-Proton e snapshot de driver Vulkan RADV usados pelos ports.",
                "GE-Proton and Vulkan RADV snapshot used by ports.",
                root.join("runtime"),
            ),
            item(
                app,
                "fusion_xmem",
                "Xmem (Fusion)",
                "Xmem (Fusion)",
                "Instalação gerenciada do Xmem. Saves externos e pasta do jogo não são apagados.",
                "Managed Xmem install. External saves and game folder are not deleted.",
                root.join("ports/xmem"),
            ),
            item(
                app,
                "fusion_larp_xmem",
                "larp-xmem",
                "larp-xmem",
                "Pacote do larp-xmem gerenciado pelo Fusion.",
                "larp-xmem package managed by Fusion.",
                root.join("runtime/ports/larpcity"),
            ),
            item(
                app,
                "fusion_lmb",
                "larp-more-better",
                "larp-more-better",
                "Pacote do larp-more-better gerenciado pelo Fusion.",
                "larp-more-better package managed by Fusion.",
                root.join("ports/larp_more_better"),
            ),
            item(
                app,
                "fusion_logs",
                "Logs do Fusion",
                "Fusion logs",
                "Registros de instalação e execução.",
                "Installation and execution logs.",
                root.join("logs"),
            ),
        ],
    };
    let trash = trash_entries(&root);
    AppInventory {
        app,
        root,
        free_bytes,
        items,
        trash,
    }
}

pub fn load_inventory() -> Inventory {
    Inventory {
        hermes: root_info(AppKind::Hermes),
        fusion: root_info(AppKind::Fusion),
        active_session: active_xmem_session(),
    }
}

fn prepare_trash(root: &Path) -> Result<PathBuf> {
    let dir = trash_dir(root);
    fs::create_dir_all(&dir).map_err(|e| LauncherError::io(&dir, e))?;
    Ok(dir)
}

pub fn trash_item(app: AppKind, item_id: &str, english: bool) -> Result<String> {
    if active_xmem_session() {
        return Err(LauncherError::Validation(if english {
            "A game session is active; close the game before removing ports.".into()
        } else {
            "Há uma sessão ativa; encerre o jogo antes de remover ports.".into()
        }));
    }
    let inventory = load_inventory();
    let Some(target) = inventory.find_item(app, item_id) else {
        return Err(LauncherError::Validation(if english {
            "Managed item not found.".into()
        } else {
            "Item gerenciado não encontrado.".into()
        }));
    };
    if !target.present || !target.path.exists() {
        return Err(LauncherError::Validation(if english {
            "This item no longer exists on disk.".into()
        } else {
            "Este item já não existe no disco.".into()
        }));
    }
    let root = effective_root(app);
    let trash = prepare_trash(&root)?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let dest = trash.join(format!("{}-{ts}", target.id));
    fs::rename(&target.path, &dest).map_err(|e| LauncherError::io(&target.path, e))?;
    if english {
        Ok(format!(
            "{} moved to {}/.trash and can be restored until the trash is emptied. Saves and the game folder are not deleted.",
            target.label_en,
            root.display()
        ))
    } else {
        Ok(format!(
            "{} movido para {}/.trash e poderá ser restaurado até esvaziar a lixeira. Saves e a pasta do jogo não são apagados.",
            target.label_pt,
            root.display()
        ))
    }
}

pub fn empty_trash(app: AppKind, english: bool) -> Result<String> {
    if active_xmem_session() {
        return Err(LauncherError::Validation(if english {
            "A game session is active; close the game before emptying the trash.".into()
        } else {
            "Há uma sessão ativa; encerre o jogo antes de esvaziar a lixeira.".into()
        }));
    }
    let root = effective_root(app);
    let dir = trash_dir(&root);
    if !dir.is_dir() {
        return Ok(if english {
            "Trash is already empty.".into()
        } else {
            "A lixeira já está vazia.".into()
        });
    }
    let mut removed = 0usize;
    for entry in fs::read_dir(&dir)
        .map_err(|e| LauncherError::io(&dir, e))?
        .flatten()
    {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| LauncherError::io(&path, e))?;
        if meta.file_type().is_dir() {
            fs::remove_dir_all(&path).map_err(|e| LauncherError::io(&path, e))?;
        } else {
            fs::remove_file(&path).map_err(|e| LauncherError::io(&path, e))?;
        }
        removed += 1;
    }
    if english {
        Ok(format!("Trash emptied ({removed} item(s) removed)."))
    } else {
        Ok(format!("Lixeira esvaziada ({removed} item(ns) removido(s))."))
    }
}
