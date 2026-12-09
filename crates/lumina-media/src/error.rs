use thiserror::Error;

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Image error: {0}")]
    Image(#[from] image::ImageError),
    #[error("Database error: {0}")]
    Db(#[from] lumina_db::DbError),
    #[error("Unsupported format: {0}")]
    Unsupported(String),
}

pub type MediaResult<T> = std::result::Result<T, MediaError>;