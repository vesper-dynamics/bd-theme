//! Why a theme name or design document was refused.
use std::fmt;

/// No built-in theme has that name. See [`Theme::NAMES`](crate::Theme::NAMES).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnknownTheme;

impl fmt::Display for UnknownTheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("unknown theme")
    }
}

impl std::error::Error for UnknownTheme {}

/// Why a design document was refused. The whole document is refused at once.
#[cfg(feature = "files")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum DesignError {
    /// The document is larger than 64 KiB.
    TooLarge,
    /// The text is not the JSON or TOML it looks like.
    Syntax(&'static str),
    /// `extends` names no built-in design.
    UnknownTheme,
    /// A key has no meaning in a design.
    UnknownKey,
    /// A style is given for a role that does not exist.
    UnknownRole,
    /// A known key has a value it cannot take.
    Value(&'static str),
}

#[cfg(feature = "files")]
impl fmt::Display for DesignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "theme exceeds 64 KiB",
            Self::Syntax(reason) | Self::Value(reason) => reason,
            Self::UnknownTheme => "unknown theme",
            Self::UnknownKey => "unknown theme key",
            Self::UnknownRole => "unknown role",
        })
    }
}

#[cfg(feature = "files")]
impl std::error::Error for DesignError {}

#[cfg(feature = "files")]
impl From<UnknownTheme> for DesignError {
    fn from(_: UnknownTheme) -> Self {
        Self::UnknownTheme
    }
}
