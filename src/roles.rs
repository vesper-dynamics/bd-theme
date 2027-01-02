//! Renderer-neutral emphasis, stable command names and runtime theme switching.
use crate::Theme;
use std::str::FromStr;

/// Meaning of text in a view. Keep focus and warnings visible in monochrome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Main content.
    Body,
    /// Titles and actions.
    Accent,
    /// Supporting information.
    Muted,
    /// Currently focused row.
    Focus,
    /// Matching text on a normal row.
    Match,
    /// Matching text retaining the focus background.
    FocusMatch,
    /// Validation or availability warning.
    Alert,
    /// Secondary surface.
    Panel,
    /// Floating surface.
    Raised,
    /// Inactive boundary.
    Border,
    /// Active boundary.
    Active,
    /// Successful outcome.
    Success,
    /// Failed operation.
    Error,
    /// Unavailable control.
    Disabled,
    /// Pointer target.
    Hover,
    /// Pressed button.
    Pressed,
    /// Source text.
    Code,
    /// Informational message.
    Info,
    /// First chart series.
    Series1,
    /// Second chart series.
    Series2,
    /// Third chart series.
    Series3,
    /// Chart grid.
    Grid,
    /// Updated value.
    Changed,
    /// Editor line numbers.
    Gutter,
    /// Syntax keyword.
    Keyword,
    /// Syntax literal.
    Literal,
    /// Syntax comment.
    Comment,
    /// Problem with a text range.
    Diagnostic,
    /// Active insertion point.
    Caret,
    /// Fourth chart series.
    Series4,
}

/// A portable subset of text styling. Absent colors use terminal defaults.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    /// Indexed foreground.
    pub fg: Option<u8>,
    /// Indexed background.
    pub bg: Option<u8>,
    /// Strong emphasis.
    pub bold: bool,
    /// Match indicator.
    pub underline: bool,
    /// Monochrome focus indicator.
    pub reverse: bool,
}

impl Theme {
    /// CLI names in chooser order, matching configuration serialization.
    pub const NAMES: &'static [&'static str] = &[
        "vesper", "aurora", "ember", "matrix", "mono", "obsidian", "dawn", "ocean", "forest",
        "rose", "solar", "arctic", "midnight", "dark", "light", "dragon",
    ];

    /// Stable lowercase configuration name.
    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    /// Cycle through all themes without persisting a change.
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    /// Resolve a semantic style without reading terminal or environment state.
    pub fn paint(self, role: Role) -> Paint {
        use Role::*;
        let focused = matches!(role, Focus | FocusMatch | Caret);
        let mut paint = Paint {
            bold: matches!(
                role,
                Keyword | Diagnostic | Accent | Alert | Error | Active | Pressed | Success
            ) || focused,
            underline: matches!(role, Match | FocusMatch | Diagnostic | Caret),
            reverse: focused && self == Self::Mono,
            ..Paint::default()
        };
        if let Some(palette) = crate::palettes::curated(self) {
            let (fg, bg) = palette.role(role);
            paint.fg = Some(fg);
            paint.bg = Some(bg);
            return paint;
        }
        if let Some(c) = self.colors() {
            paint.fg = Some(match role {
                Panel | Raised | Body => c.foreground,
                Comment | Gutter | Border | Grid | Disabled => c.muted,
                Active | Info | Series1 | Hover => c.accent,
                Keyword | Series4 | Pressed | Changed | Code => c.highlight,
                Literal | Success | Series2 => 115,
                Diagnostic | Error => 210,
                Series3 => 215,
                Muted => c.muted,
                Accent => c.accent,
                Alert => c.alert,
                Caret | Focus => c.selected.0,
                Match | FocusMatch => c.highlight,
            });
            paint.bg = Some(if focused { c.selected.1 } else { c.background });
        }
        if self != Self::Mono
            && let Some(c) = self.colors()
        {
            match role {
                Panel | Hover => paint.bg = Some(c.background + 1),
                Raised => paint.bg = Some(c.background + 2),
                Pressed => paint.bg = Some(c.selected.1),
                _ => {}
            }
        } else if matches!(role, Pressed | Hover) {
            paint.reverse = true;
        }
        paint
    }
}

impl FromStr for Theme {
    type Err = crate::UnknownTheme;
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|v| v.name() == name)
            .ok_or(crate::UnknownTheme)
    }
}

#[test]
fn names_and_focus_round_trip() {
    let mut cycle = Theme::default();
    for (theme, name) in Theme::ALL.into_iter().zip(Theme::NAMES) {
        assert_eq!(cycle, theme);
        assert_eq!(name.parse(), Ok(theme));
        let focus = theme.paint(Role::Focus);
        let hit = theme.paint(Role::FocusMatch);
        assert!(hit.underline && (hit.reverse || hit.bg.is_some()));
        assert_eq!(hit.bg, focus.bg);
        cycle = cycle.next();
    }
    assert_eq!(cycle, Theme::default());
    assert_eq!("other".parse::<Theme>(), Err(crate::UnknownTheme));
}

impl Role {
    /// Complete list in configuration order.
    pub const ALL: [Role; 30] = [
        Self::Body,
        Self::Accent,
        Self::Muted,
        Self::Focus,
        Self::Match,
        Self::FocusMatch,
        Self::Alert,
        Self::Panel,
        Self::Raised,
        Self::Border,
        Self::Active,
        Self::Success,
        Self::Error,
        Self::Disabled,
        Self::Hover,
        Self::Pressed,
        Self::Code,
        Self::Info,
        Self::Series1,
        Self::Series2,
        Self::Series3,
        Self::Grid,
        Self::Changed,
        Self::Gutter,
        Self::Keyword,
        Self::Literal,
        Self::Comment,
        Self::Diagnostic,
        Self::Caret,
        Self::Series4,
    ];
    /// Lowercase identity used in theme files.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Body => "body",
            Self::Accent => "accent",
            Self::Muted => "muted",
            Self::Focus => "focus",
            Self::Match => "match",
            Self::FocusMatch => "focus_match",
            Self::Alert => "alert",
            Self::Panel => "panel",
            Self::Raised => "raised",
            Self::Border => "border",
            Self::Active => "active",
            Self::Success => "success",
            Self::Error => "error",
            Self::Disabled => "disabled",
            Self::Hover => "hover",
            Self::Pressed => "pressed",
            Self::Code => "code",
            Self::Info => "info",
            Self::Series1 => "series1",
            Self::Series2 => "series2",
            Self::Series3 => "series3",
            Self::Grid => "grid",
            Self::Changed => "changed",
            Self::Series4 => "series4",
            Self::Caret => "caret",
            Self::Diagnostic => "diagnostic",
            Self::Comment => "comment",
            Self::Literal => "literal",
            Self::Keyword => "keyword",
            Self::Gutter => "gutter",
        }
    }
}
