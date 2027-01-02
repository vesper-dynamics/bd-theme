//! Stable visual identities and semantic color roles for Baby Dragon clients.
#![deny(missing_docs)]
mod color;
mod design;
mod error;
#[cfg(feature = "files")]
mod files;
mod palettes;
mod roles;
#[cfg(feature = "settings")]
pub mod settings;
pub use color::{Depth, Ink};
pub use design::{Border, Design, State, Style};
#[cfg(feature = "files")]
pub use error::DesignError;
pub use error::UnknownTheme;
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
    /// Black and blood-red Baby Dragon identity.
    Dragon,
}
/// The exact user-approved 4K default wallpaper. Only consumers that use it
/// embed the image; terminal-only consumers need not enable wallpaper.
#[cfg(feature = "wallpaper")]
pub const DEFAULT_WALLPAPER_PNG: &[u8] = include_bytes!("../assets/wallpapers/baby-dragon-4k.png");
/// Exact native dimensions of the built-in image.
#[cfg(feature = "wallpaper")]
pub const DEFAULT_WALLPAPER_DIMENSIONS: (u32, u32) = (3840, 2160);

/// Returns `true` when the `NO_COLOR` environment variable is present.
pub fn no_color() -> bool {
    std::env::var_os("NO_COLOR").is_some()
}

static ANSI_FG_CUES: std::sync::LazyLock<[[String; Role::ALL.len()]; Theme::ALL.len()]> =
    std::sync::LazyLock::new(|| {
        Theme::ALL.map(|theme| {
            Role::ALL.map(|role| {
                let paint = theme.paint(role);
                let Some(fg) = paint.fg else {
                    return String::new();
                };
                let bold = if paint.bold { "1;" } else { "" };
                let underline = if paint.underline { "4;" } else { "" };
                format!("\x1b[{bold}{underline}38;5;{fg}m")
            })
        })
    });

impl Theme {
    /// Product appearance for graphical and terminal applications with no saved
    /// or explicit choice. `Theme::default()` stays Vesper for stored settings.
    pub const PRODUCT_DEFAULT: Self = Self::Dragon;

    /// Stable display labels and values for the theme chooser.
    pub const ALL: [Self; 16] = [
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
        Self::Dragon,
    ];

    /// Honor an explicit request for monochrome without changing saved settings.
    pub const fn resolve(self, monochrome: bool) -> Self {
        if monochrome { Self::Mono } else { self }
    }

    /// Cached ANSI SGR foreground cue for `role` under this theme, preserving
    /// the terminal's background. Returns an empty string for `Theme::Mono` or
    /// default ink.
    pub fn ansi_fg(self, role: Role) -> &'static str {
        &ANSI_FG_CUES[self as usize][role as usize]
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
    for theme in Theme::ALL {
        for role in Role::ALL {
            let cue = theme.ansi_fg(role);
            if let Some(fg) = theme.paint(role).fg {
                assert!(cue.ends_with(&format!("38;5;{fg}m")));
            } else {
                assert!(cue.is_empty());
            }
        }
    }
}

#[cfg(all(test, feature = "wallpaper"))]
#[test]
fn built_in_wallpaper_has_its_declared_native_dimensions() {
    assert_eq!(&DEFAULT_WALLPAPER_PNG[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&DEFAULT_WALLPAPER_PNG[12..16], b"IHDR");
    let width = u32::from_be_bytes([
        DEFAULT_WALLPAPER_PNG[16],
        DEFAULT_WALLPAPER_PNG[17],
        DEFAULT_WALLPAPER_PNG[18],
        DEFAULT_WALLPAPER_PNG[19],
    ]);
    let height = u32::from_be_bytes([
        DEFAULT_WALLPAPER_PNG[20],
        DEFAULT_WALLPAPER_PNG[21],
        DEFAULT_WALLPAPER_PNG[22],
        DEFAULT_WALLPAPER_PNG[23],
    ]);
    assert_eq!((width, height), DEFAULT_WALLPAPER_DIMENSIONS);
    assert!(DEFAULT_WALLPAPER_PNG.len() as u64 <= settings::MAX_WALLPAPER_BYTES);
}
