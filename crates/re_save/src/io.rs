//! Errors of reading and writing save files.

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SaveError(pub(crate) &'static str);

pub(crate) type Result<T> = std::result::Result<T, SaveError>;

macro_rules! ensure {
    ($condition:expr, $message:literal $(,)?) => {
        if !$condition {
            return Err(SaveError($message));
        }
    };
}
pub(crate) use ensure;
