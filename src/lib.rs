//! Stable visual identities and semantic color roles for Baby Dragon clients.
#![deny(missing_docs)]
mod color;
mod design;
#[cfg(feature = "files")]
mod files;
mod palettes;
mod roles;
#[cfg(feature = "settings")]
pub mod settings;
pub use color::{Depth, Ink};
pub use design::{Border, Design, State, Style};
pub use roles::{Paint, Role};
use serde::{Deserialize, Serialize};

/// Visual theme used by transient surfaces.
#[derive(Default, Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Violet on charcoal.
    #[default]
    Vesper,
    /// Mint on dark slate.
    Aurora,
    /// Warm gold on dark gray.
    Ember,
    /// Phosphor green on black with a deep green selection.
    Matrix,
    /// Terminal default colors.
    Mono,
    /// Cool graphite and periwinkle.
    Obsidian,
    /// Warm ivory with plum accents.
    Dawn,
    /// Deep ocean blue and cyan.
    Ocean,
    /// Woodland green and warm cream.
    Forest,
    /// Dark rose and soft pink.
    Rose,
    /// Amber and ochre on dark charcoal.
    Solar,
    /// Frosted white and cool blue.
    Arctic,
    /// Midnight blue and pale indigo.
    Midnight,
    /// Neutral Material-inspired dark palette.
    Dark,
    /// Neutral Material-inspired light palette.
    Light,
}
impl Theme {
    /// Stable display labels and values for the theme chooser.
    pub const ALL: [Self; 15] = [
        Self::Vesper,
        Self::Aurora,
        Self::Ember,
        Self::Matrix,
        Self::Mono,
        Self::Obsidian,
        Self::Dawn,
        Self::Ocean,
        Self::Forest,
        Self::Rose,
        Self::Solar,
        Self::Arctic,
        Self::Midnight,
        Self::Dark,
        Self::Light,
    ];

    /// Honor an explicit request for monochrome without changing saved settings.
    pub const fn resolve(self, monochrome: bool) -> Self {
        if monochrome { Self::Mono } else { self }
    }
}

/// Indexed role colors. Renderers choose their own emphasis and text markers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    /// Normal text.
    pub foreground: u8,
    /// Normal background.
    pub background: u8,
    /// Titles and primary actions.
    pub accent: u8,
    /// Supporting text.
    pub muted: u8,
    /// Selected text and background, respectively.
    pub selected: (u8, u8),
    /// Matching text.
    pub highlight: u8,
    /// Warning or validation error.
    pub alert: u8,
}

impl Theme {
    /// Stable xterm-256 roles. Monochrome callers should use text and emphasis.
    pub const fn colors(self) -> Option<Colors> {
        let (accent, active) = match self {
            Self::Vesper => (183, 60),
            Self::Aurora => (115, 23),
            Self::Ember => (215, 94),
            Self::Matrix => {
                return Some(Colors {
                    foreground: 83,
                    background: 232,
                    accent: 46,
                    muted: 71,
                    selected: (195, 22),
                    highlight: 154,
                    alert: 222,
                });
            }
            Self::Mono => return None,
            other => {
                return match palettes::curated(other) {
                    Some(p) => Some(p.colors),
                    None => None,
                };
            }
        };
        Some(Colors {
            foreground: 253,
            background: 234,
            accent,
            muted: 146,
            selected: (231, active),
            highlight: 229,
            alert: 216,
        })
    }
}

#[test]
fn monochrome_is_a_temporary_override() {
    for theme in Theme::ALL {
        assert_eq!(theme.resolve(false), theme);
        assert_eq!(theme.resolve(true).colors(), None);
        if let Some(colors) = theme.colors() {
            assert_ne!(colors.selected.0, colors.selected.1);
            assert_ne!(colors.foreground, colors.background);
        }
    }
    assert_eq!(Theme::default(), Theme::Vesper);
}
