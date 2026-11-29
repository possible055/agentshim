use thiserror::Error;

#[derive(Debug, Error)]
pub enum DocxError {
    #[error(transparent)]
    Core(#[from] crate::core::Error),
}

pub type Result<T> = std::result::Result<T, DocxError>;
