use thiserror::Error;

#[derive(Debug, Error)]
pub enum XlsxError {
    #[error(transparent)]
    Core(#[from] crate::core::Error),
}

pub type Result<T> = std::result::Result<T, XlsxError>;
