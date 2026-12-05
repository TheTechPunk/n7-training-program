//! N7 Training Program core: builds synthetic Mass Effect 1 end-game character exports.

pub mod api;
pub mod catalog;
pub mod dossier;
pub mod estimate;
pub mod format;
pub mod install;
pub mod model;
pub mod profile;
pub mod rules;
pub mod template;
pub mod update_sig;
pub mod validate;

pub use profile::Profile;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("save format: {0}")]
    Format(String),
    #[error("checksum mismatch (stored {stored:08x}, computed {calc:08x})")]
    Checksum { stored: u32, calc: u32 },
    #[error("{0}")]
    Unsupported(String),
    #[error("catalog: {0}")]
    Catalog(String),
    #[error("profile: {0}")]
    Profile(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
