use std::path::PathBuf;

use crate::Module;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not an AMC project: options.xml is missing")]
    NotAProject(PathBuf),
    #[error("cannot access {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("cannot parse {path}: {source}")]
    Xml {
        path: PathBuf,
        source: roxmltree::Error,
    },
    #[error("the option {0} cannot have this value")]
    InvalidOption(String),
    #[error("AMC has no profile {0:?}")]
    UnknownProfile(String),
    #[error("cannot use the {module} database: {source}")]
    Sql {
        module: Module,
        source: rusqlite::Error,
    },
    #[error("the {module} database has an invalid version: {version:?}")]
    InvalidVersion { module: Module, version: String },
    #[error("the {0} database is missing")]
    Missing(Module),
    #[error(
        "the {module} database has version {found}, newer than the supported version {supported}"
    )]
    TooNew {
        module: Module,
        found: u32,
        supported: u32,
    },
    #[error("{0} exists already")]
    Exists(PathBuf),
    #[error("the {0} database was written by an older AMC: upgrade the project first")]
    TooOld(Module),
    #[error("the {module} database has version {version}, which cannot be upgraded")]
    NoUpgradePath { module: Module, version: u32 },
}

impl Error {
    pub(crate) fn sql(module: Module) -> impl FnOnce(rusqlite::Error) -> Self {
        move |source| Self::Sql { module, source }
    }

    pub(crate) fn too_new(module: Module, found: u32) -> Self {
        Self::TooNew {
            module,
            found,
            supported: module.current_version(),
        }
    }

    pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}
