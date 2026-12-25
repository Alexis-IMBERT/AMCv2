//! Access to projects created by Auto Multiple Choice (AMC).
//!
//! Opening a project never changes it. Databases written by an older AMC are
//! only modified by [`Project::upgrade`], after a backup.

mod command;
mod database;
mod error;
mod legacy;
mod options;
mod paths;
mod preferences;
mod project;
mod schema;
mod upgrade;

pub use command::command;
pub use database::{Module, Status};
pub use error::{Error, Result};
pub use options::{Options, Value};
pub use paths::Shortcuts;
pub use preferences::Preferences;
pub use project::{ModuleSummary, Project, Subject, Summary, Version};
pub use upgrade::Upgraded;

/// File of the pages that somebody verified, with the databases of AMC, which
/// ignores it.
pub const VERIFIED_PAGES: &str = "amcv2-verified.sqlite";
