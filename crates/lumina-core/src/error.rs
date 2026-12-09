use thiserror::Error;

#[derive(Debug, Error)]
pub enum LuminaError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Platform operation failed: {0}")]
    Platform(String),
}

pub type Result<T> = std::result::Result<T, LuminaError>;