use std::{io, path::PathBuf};

use thiserror::Error;

pub type Result<T> = std::result::Result<T, LauncherError>;

#[derive(Debug, Error)]
pub enum LauncherError {
    #[error("{0}")]
    Validation(String),
    #[error("{program} terminou com código {code:?}; detalhes em {log}")]
    External {
        program: String,
        code: Option<i32>,
        log: PathBuf,
    },
    #[error("Não foi possível acessar {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("A configuração TOML é inválida: {0}")]
    ParseConfig(#[from] toml::de::Error),
    #[error("Não foi possível serializar a configuração: {0}")]
    SerializeConfig(#[from] toml::ser::Error),
    #[error("JSON inválido: {0}")]
    ParseJson(#[from] serde_json::Error),
    #[error("Versão de configuração {found} não suportada; esperada: {expected}")]
    UnsupportedSchema { found: u32, expected: u32 },
    #[error("O arquivo de configuração excede o limite de {0} bytes")]
    ConfigTooLarge(usize),
}

impl LauncherError {
    pub(crate) fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
