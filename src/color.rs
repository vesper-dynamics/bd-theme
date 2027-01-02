//! Portable color conversion and approximate contrast for terminal palettes.

/// Supported display capability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// Use terminal defaults and emphasis only.
    Mono,
    /// Basic palette and its bright variants.
    Ansi16,
    /// Indexed xterm palette.
    Indexed,
    /// RGB and indexed colors.
    TrueColor,
}

impl Depth {
    /// Classify a nominal color count, such as the one a terminal reports.
    pub const fn from_colors(colors: u32) -> Self {
        match colors {
            0 => Self::Mono,
            1..=16 => Self::Ansi16,
            17..=256 => Self::Indexed,
            _ => Self::TrueColor,
        }
    }
}

/// A portable foreground or background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// Terminal default.
    Default,
    /// Terminal palette slot.
    Index(u8),
    /// sRGB channels.
    Rgb(u8, u8, u8),
}

impl Ink {
    /// Nominal xterm color. The first sixteen slots are often remapped.
    pub fn rgb(self) -> Option<[u8; 3]> {
        let levels = [0, 95, 135, 175, 215, 255];
        Some(match self {
            Self::Default => return None,
            Self::Rgb(r, g, b) => [r, g, b],
            Self::Index(i @ 0..=15) => {
                let value = if i >= 8 { 255 } else { 128 };
                match i {
                    7 => [192; 3],
                    8 => [128; 3],
                    _ => [1, 2, 4].map(|bit| if i & bit != 0 { value } else { 0 }),
                }
            }
            Self::Index(i @ 16..=231) => {
                let n = usize::from(i) - 16;
                [levels[n / 36], levels[n / 6 % 6], levels[n % 6]]
            }
            Self::Index(i) => [8 + (i - 232) * 10; 3],
        })
    }

    /// Prefer an existing palette slot, otherwise minimize squared RGB error.
    pub fn resolve(self, depth: Depth) -> Self {
        let (start, end) = match depth {
            Depth::Mono => return Self::Default,
            Depth::TrueColor => return self,
            Depth::Indexed if matches!(self, Self::Index(_)) => return self,
            Depth::Indexed => (16, 256),
            Depth::Ansi16 if matches!(self, Self::Index(0..=15)) => return self,
            Depth::Ansi16 => (0, 16),
        };
        let Some(rgb) = self.rgb() else {
            return self;
        };
        let best = (start..end)
            .min_by_key(|&i| {
                let other = Self::Index(i as u8).rgb().unwrap_or_default();
                rgb.into_iter()
                    .zip(other)
                    .map(|(x, y)| i32::from(x.abs_diff(y)).pow(2))
                    .sum::<i32>()
            })
            .unwrap_or(0);
        Self::Index(best as u8)
    }

    /// Contrast ratio for two known colors, from 1 to 21.
    pub fn contrast(self, other: Self) -> Option<f64> {
        let brightness = |rgb: [u8; 3]| {
            let [r, g, b] = rgb.map(|channel| {
                let v = f64::from(channel) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let a = brightness(self.rgb()?);
        let b = brightness(other.rgb()?);
        Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
    }
}

#[test]
fn depth_follows_the_reported_color_count() {
    for (colors, depth) in [
        (0, Depth::Mono),
        (16, Depth::Ansi16),
        (256, Depth::Indexed),
        (1 << 24, Depth::TrueColor),
    ] {
        assert_eq!(Depth::from_colors(colors), depth);
    }
}
