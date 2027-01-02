//! Why shared settings could not be read or saved, by what a caller can do.
use std::{fmt, io};

/// A failed settings operation. The settings were not changed.
#[derive(Debug)]
#[non_exhaustive]
pub enum SettingsError {
    /// The requested value or file can never be accepted. Choose another.
    Invalid(&'static str),
    /// The saved settings are not usable as they are, and were left alone.
    Malformed(&'static str),
    /// The settings or a reviewed file changed since they were read. Review again.
    Conflict(&'static str),
    /// Another program is writing the settings. Try again.
    Busy,
    /// This platform cannot do it safely.
    Unsupported(&'static str),
    /// The system refused to read or write a file.
    Io(io::Error),
}

impl SettingsError {
    /// The same problem, found in the saved settings instead of a request.
    pub(super) fn in_document(self) -> Self {
        match self {
            Self::Invalid(reason) => Self::Malformed(reason),
            other => other,
        }
    }
}

impl From<io::Error> for SettingsError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason)
            | Self::Malformed(reason)
            | Self::Conflict(reason)
            | Self::Unsupported(reason) => f.write_str(reason),
            Self::Busy => f.write_str("Settings are being written by another program; try again"),
            Self::Io(source) => write!(f, "could not access the file: {source}"),
        }
    }
}

impl std::error::Error for SettingsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(source) => Some(source),
            _ => None,
        }
    }
}
