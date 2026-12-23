//! Outerwordy core. Everything the desktop app and the `ow` CLI share.
//!
//! The data lives in a plain Git repository ("the data repo"): one folder per project with a
//! `project.json`. This crate reads and writes those files, derives each project's stage,
//! merges patches from ChatGPT or Claude, grows the pixel creature for each project and reads
//! Claude Code session transcripts from the local machine.

pub mod agents;
pub mod ask;
pub mod cache;
pub mod claude_update;
pub mod coach;
pub mod config;
pub mod digest;
pub mod discover;
pub mod github;
pub mod local_paths;
pub mod merge;
pub mod model;
pub mod notes;
pub mod patch;
pub mod presence;
pub mod progress;
pub mod repo;
pub mod session_state;
pub mod sessions;
pub mod shell_path;
pub mod sigil;
pub mod stage;
pub mod store;
pub mod terminal;
pub mod terms;
pub mod tidy;
pub mod update;
pub mod usage;
pub mod write;

pub use config::Config;
pub use model::{Decision, Domain, Move, MoveKind, MoveState, Note, NoteKind, Plan, Project, Resource, Size, Touch};
pub use patch::{apply_envelope, preview_envelope, Change, Envelope, Op, Preview};
pub use sessions::{Session, SessionScanner};
pub use sigil::{sigil, Cell};
pub use stage::{derive_stage, Stage, StageInput, NOW_WINDOW_DAYS};
pub use store::{Store, SyncReport};

/// Schema identifier every envelope must carry.
pub const SCHEMA: &str = "outerwordy/v1";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid envelope: {0}")]
    Invalid(String),
    #[error("unknown project `{0}`; include title and domain to create it")]
    UnknownProject(String),
    #[error("git: {0}")]
    Git(String),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;
