use thiserror::Error;

#[derive(Debug, Error)]
pub enum PptxError {
    #[error(transparent)]
    Core(#[from] crate::core::Error),
}

pub type Result<T> = std::result::Result<T, PptxError>;
