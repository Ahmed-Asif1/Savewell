use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SavewellError {
    #[error("Could not read or write file {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Unsupported save format for {path}: {reason}")]
    UnsupportedFormat { path: PathBuf, reason: String },

    #[error("Invalid save data: {0}")]
    Parse(String),

    #[error("Failed to encode save data: {0}")]
    Serialize(String),

    #[error("Invalid field path '{0}'")]
    InvalidPointer(String),

    #[error("Field not found: '{0}'")]
    PointerNotFound(String),

    #[error("Validation failed: {0}")]
    Validation(String),

    #[error("The save file changed on disk after preview. Run preview again before saving.")]
    StalePreview,

    #[error("The game appears to be running ({0}). Close the game before saving, or pass force to override.")]
    GameRunning(String),

    #[error(
        "This save version ({version}) is newer or unrecognized; opened read-only for safety."
    )]
    UnsupportedVersion { version: i64 },

    #[error("Access denied: '{0}' is outside approved save folders.")]
    PathNotAllowed(PathBuf),

    #[error("Backup error: {0}")]
    Backup(String),
}

pub type Result<T> = std::result::Result<T, SavewellError>;
