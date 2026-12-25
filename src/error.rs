use std::fmt;
use std::io;
use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Io {
        context: String,
        path: Option<PathBuf>,
        source: io::Error,
    },
    InvalidColor(String),
    InvalidUtf8 {
        path: PathBuf,
    },
    Resource(String),
}

impl Error {
    pub fn io(context: impl Into<String>, path: Option<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            path,
            source,
        }
    }

    pub fn invalid_color(raw: impl Into<String>) -> Self {
        Self::InvalidColor(raw.into())
    }

    pub fn resource(msg: impl Into<String>) -> Self {
        Self::Resource(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                context,
                path: Some(path),
                source,
            } => write!(f, "{context} ({}): {source}", path.display()),
            Self::Io {
                context,
                path: None,
                source,
            } => write!(f, "{context}: {source}"),
            Self::InvalidColor(raw) => write!(f, "Invalid colour value: {raw}"),
            Self::InvalidUtf8 { path } => {
                write!(f, "File is not valid UTF-8: {}", path.display())
            }
            Self::Resource(msg) => write!(f, "Resource error: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display_prints_readable_message() -> Result<()> {
        let err = Error::invalid_color("#nope");
        assert_eq!(err.to_string(), "Invalid colour value: #nope");

        let io_err = Error::io(
            "Could not read file",
            Some(PathBuf::from("/tmp/sample.rs")),
            io::Error::new(io::ErrorKind::NotFound, "not found"),
        );
        assert!(io_err.to_string().contains("Could not read file"));
        assert!(io_err.to_string().contains("/tmp/sample.rs"));
        Ok(())
    }
}
