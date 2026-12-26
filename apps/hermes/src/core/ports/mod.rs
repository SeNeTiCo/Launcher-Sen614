use crate::error::Result;
pub use sen614_core::dependencies::{DependencyProvider, PortDependencies};
use std::path::PathBuf;

pub mod pengvin;
pub mod pengvin_fallback;

#[derive(Debug, Clone, Copy)]
pub struct PortInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
    pub link: &'static str,
}

#[derive(Debug, Clone)]
pub enum PortStatus {
    NotInstalled,
    Installed { launcher: PathBuf },
}

impl PortStatus {
    pub fn is_installed(&self) -> bool {
        matches!(self, Self::Installed { .. })
    }
}

pub struct InstallContext {
    pub authorized: bool,
}

pub trait PortAdapter: DependencyProvider + Send + Sync {
    fn info(&self) -> PortInfo;
    fn status(&self) -> Result<PortStatus>;
    fn install(&self, ctx: &InstallContext, progress: &dyn Fn(&str)) -> Result<String>;
    fn open(&self) -> Result<()>;
}

/// Catalog of ports shown by the launcher. New ports with their own launcher
/// only need a new module implementing `PortAdapter` and an entry here.
pub fn catalog() -> Vec<Box<dyn PortAdapter>> {
    vec![Box::new(pengvin::PengVin)]
}
