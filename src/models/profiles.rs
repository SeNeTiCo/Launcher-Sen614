use crate::{
    error::{LauncherError, Result},
    models::graphics::GraphicsSettings,
    services::{processes, storage::ConfigStore},
};
use serde::{Deserialize, Serialize};
use std::path::Path;
// Explicit unlock also releases a lock inherited briefly by another thread's spawned child.
struct ProfileLock(std::fs::File);
impl Drop for ProfileLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: u64,
    pub name: String,
    pub owner_port: String,
    pub graphics: GraphicsSettings,
}
impl std::fmt::Display for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} · {}", self.name, self.owner_port)
    }
}
impl PartialEq for Profile {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for Profile {}
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub next_id: u64,
}
impl Library {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("profiles.toml");
        let text = match crate::services::signatures::read_text(&path, 262144) {
            Ok(s) => s,
            Err(LauncherError::Io { source, .. })
                if source.kind() == std::io::ErrorKind::NotFound =>
            {
                return Ok(Self::default());
            }
            Err(e) => return Err(e),
        };
        let lib: Self = toml::from_str(&text)?;
        if lib.profiles.len() > 128 {
            return Err(LauncherError::Validation(
                "Limite de perfis excedido".into(),
            ));
        }
        let mut ids = std::collections::BTreeSet::new();
        for p in &lib.profiles {
            p.graphics.validate()?;
            if !ids.insert(p.id) || p.id >= lib.next_id {
                return Err(LauncherError::Validation(
                    "Índice de perfis inválido".into(),
                ));
            }
        }
        Ok(lib)
    }
    pub fn create(&mut self, port: &str, name: &str, graphics: GraphicsSettings) -> Result<u64> {
        graphics.validate()?;
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 60
            || name.chars().any(char::is_control)
            || self.profiles.len() >= 128
        {
            return Err(LauncherError::Validation(
                "Nome de perfil inválido ou limite atingido".into(),
            ));
        }
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| LauncherError::Validation("Limite de identificadores".into()))?;
        self.profiles.push(Profile {
            id,
            name: name.into(),
            owner_port: port.into(),
            graphics,
        });
        Ok(id)
    }
    pub fn transaction(root: &Path, edit: impl FnOnce(&mut Self) -> Result<()>) -> Result<Self> {
        let _lock = ProfileLock(processes::exclusive_lock(&root.join("profiles.lock"))?);
        let mut lib = Self::load(root)?;
        edit(&mut lib)?;
        let text = toml::to_string_pretty(&lib)?;
        if text.len() > 262144 {
            return Err(LauncherError::Validation("Biblioteca muito grande".into()));
        }
        ConfigStore::new(root.join("profiles.toml")).write_text(&text)?;
        Ok(lib)
    }
    pub fn rename(&mut self, port: &str, id: u64, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err(LauncherError::Validation("Nome de perfil inválido".into()));
        }
        self.owned(port, id)?.name = name.into();
        Ok(())
    }
    pub fn replace(&mut self, port: &str, id: u64, graphics: GraphicsSettings) -> Result<()> {
        graphics.validate()?;
        let p = self.owned(port, id)?;
        p.graphics = graphics;
        Ok(())
    }
    fn owned(&mut self, port: &str, id: u64) -> Result<&mut Profile> {
        let p = self
            .profiles
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| LauncherError::Validation("Perfil não encontrado".into()))?;
        if p.owner_port != port {
            return Err(LauncherError::Validation(
                "Este perfil só pode ser modificado no port de origem".into(),
            ));
        }
        Ok(p)
    }
    pub fn delete(&mut self, port: &str, id: u64) -> Result<()> {
        self.owned(port, id)?;
        self.profiles.retain(|p| p.id != id);
        Ok(())
    }
    pub fn save(&self, root: &Path) -> Result<()> {
        let _lock = ProfileLock(processes::exclusive_lock(&root.join("profiles.lock"))?);
        let text = toml::to_string_pretty(self)?;
        if text.len() > 262144 {
            return Err(LauncherError::Validation(
                "Biblioteca de perfis muito grande".into(),
            ));
        }
        ConfigStore::new(root.join("profiles.toml")).write_text(&text)
    }
    pub fn compatible_arguments(&self, id: u64, allowed: &[&str]) -> Result<Vec<String>> {
        let p = self
            .profiles
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| LauncherError::Validation("Perfil não encontrado".into()))?;
        let args: Vec<_> = p
            .graphics
            .arguments()
            .into_iter()
            .filter(|s| s.split_once('=').is_some_and(|(k, _)| allowed.contains(&k)))
            .collect();
        if args.is_empty() {
            return Err(LauncherError::Validation(
                "Perfil sem opções compatíveis com este port".into(),
            ));
        }
        Ok(args)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejected_foreign_update_keeps_saved_library_unchanged() {
        let temp = crate::test_support::temporary();
        let lib = Library::transaction(&temp.0, |l| {
            l.create("xmem", "Original", GraphicsSettings::default())?;
            Ok(())
        })
        .unwrap();
        let id = lib.profiles[0].id;
        let before = std::fs::read(temp.0.join("profiles.toml")).unwrap();
        assert!(
            Library::transaction(&temp.0, |l| l.replace(
                "other",
                id,
                GraphicsSettings::default()
            ))
            .is_err()
        );
        assert_eq!(std::fs::read(temp.0.join("profiles.toml")).unwrap(), before);
        Library::transaction(&temp.0, |l| l.rename("xmem", id, "Renomeado")).unwrap();
        assert_eq!(
            Library::load(&temp.0).unwrap().profiles[0].name,
            "Renomeado"
        );
    }
    #[test]
    fn foreign_profiles_are_selectable_but_not_editable() {
        let mut l = Library::default();
        let id = l
            .create("xmem", "Meu perfil", GraphicsSettings::default())
            .unwrap();
        assert!(l.replace("other", id, GraphicsSettings::default()).is_err());
        assert!(l.delete("other", id).is_err());
        assert_eq!(
            l.compatible_arguments(id, &["VICTORY_OUTPUT"]).unwrap(),
            vec!["VICTORY_OUTPUT=1920x1080"]
        );
        assert!(l.compatible_arguments(id, &["UNSUPPORTED"]).is_err());
        l.delete("xmem", id).unwrap();
        assert!(l.profiles.is_empty());
    }
    #[test]
    fn manual_values_are_validated_and_profile_roundtrips() {
        let temp = crate::test_support::temporary();
        let mut l = Library::default();
        let mut g = GraphicsSettings::default();
        g.overrides.insert("GAME".into(), "/tmp/other".into());
        assert!(l.create("xmem", "unsafe", g).is_err());
        l.create("xmem", "ok", GraphicsSettings::default()).unwrap();
        l.save(&temp.0).unwrap();
        assert_eq!(Library::load(&temp.0).unwrap().profiles.len(), 1);
    }
}
