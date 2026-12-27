use std::{fmt, io};

pub type Result<T> = std::result::Result<T, Error>;

/// Errors are reported at the output boundary, so building a chart needs no `?`.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Error {
    Empty,
    Length {
        paired: usize,
        longer: &'static str,
    },
    Rank {
        expected: usize,
        actual: usize,
    },
    #[cfg(feature = "kernix")]
    Tensor(kernix::TensorError),
    #[cfg(feature = "nodix")]
    InvalidNode(nodix::core::InvalidNode),
    InvalidColor(String),
    InvalidRange,
    TooSmall,
    ZeroColumns,
    UnsupportedFormat,
    Invalid(String),
    Backend(String),
    Io(std::sync::Arc<io::Error>),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "expected at least one plottable value, node or panel"),
            Self::Length { paired, longer } => {
                write!(f, "different lengths: unmatched {longer} at index {paired}")
            }
            Self::Rank { expected, actual } => write!(f, "expected rank {expected}, got {actual}"),
            #[cfg(feature = "kernix")]
            Self::Tensor(e) => e.fmt(f),
            #[cfg(feature = "nodix")]
            Self::InvalidNode(e) => e.fmt(f),
            Self::InvalidColor(c) => write!(f, "expected a color, got {c:?}"),
            Self::InvalidRange => write!(f, "invalid or unrepresentable numeric range"),
            Self::TooSmall => write!(f, "chart is too small for its panels or labels"),
            Self::ZeroColumns => write!(f, "grid needs at least one column"),
            Self::UnsupportedFormat => write!(f, "unsupported output format or disabled feature"),
            Self::Invalid(msg) => f.write_str(msg),
            Self::Backend(msg) => write!(f, "rendering failed: {msg}"),
            Self::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            #[cfg(feature = "kernix")]
            Self::Tensor(e) => Some(e),
            #[cfg(feature = "nodix")]
            Self::InvalidNode(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e.into())
    }
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}
