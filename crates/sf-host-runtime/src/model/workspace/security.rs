use std::{error::Error, fmt};

#[derive(Debug)]
pub enum PathSecurityError {
    InvalidRoot,
    InvalidDirectory,
    InvalidEntry,
    WorkspaceEscape,
    Io(std::io::Error),
}

impl fmt::Display for PathSecurityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot => formatter.write_str("workspace root is not a directory"),
            Self::InvalidDirectory => formatter.write_str("workspace path is not a directory"),
            Self::InvalidEntry => formatter.write_str("workspace entry cannot be represented"),
            Self::WorkspaceEscape => formatter.write_str("path resolves outside the workspace"),
            Self::Io(error) => write!(formatter, "workspace path resolution failed: {error}"),
        }
    }
}

impl Error for PathSecurityError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}
