//! Immutable appearance snapshots. Apply terminal constraints to a copy.
use crate::{Depth, Ink, Role, Theme};

/// Preferred panel geometry.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Border {
    /// Leave all four edges open.
    None,
    /// Plain line.
    Square,
    /// Rounded corners.
    #[default]
    Rounded,
    /// Thick strokes.
    Heavy,
    /// Two strokes.
    Double,
    /// Portable ASCII strokes.
    Ascii,
}

/// A resolved pair of colors and non-color cues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// Text ink.
    pub fg: Ink,
    /// Surface ink.
    pub bg: Ink,
    /// Emphasis.
    pub bold: bool,
    /// Marked text.
    pub underline: bool,
    /// Reverse video for monochrome focus.
    pub reverse: bool,
}

/// A complete visual vocabulary with no renderer or filesystem dependency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Design {
    styles: [Style; Role::ALL.len()],
    /// Preferred outline.
    pub border: Border,
    /// Horizontal inset in cells.
    pub padding: u8,
    /// Prefer ASCII markers.
    pub ascii: bool,
    /// Avoid discretionary animation.
    pub reduced_motion: bool,
}

impl From<Theme> for Design {
    fn from(theme: Theme) -> Self {
        let styles = Role::ALL.map(|role| {
            let p = theme.paint(role);
            Style {
                fg: p.fg.map_or(Ink::Default, Ink::Index),
                bg: p.bg.map_or(Ink::Default, Ink::Index),
                bold: p.bold,
                underline: p.underline,
                reverse: p.reverse,
            }
        });
        Self {
            styles,
            border: Border::Rounded,
            padding: 1,
            ascii: false,
            reduced_motion: false,
        }
    }
}

impl Theme {
    /// The complete appearance of this theme at a terminal's color depth.
    /// [`Depth::Mono`] always yields the monochrome appearance.
    pub fn design(self, depth: Depth) -> Design {
        Design::from(self.resolve(depth == Depth::Mono)).resolve(depth)
    }
}

impl Design {
    /// Light palette for bright workspaces.
    pub fn paper() -> Self {
        let mut d = Self::from(Theme::Vesper);
        for role in Role::ALL {
            use Role::*;
            let s = d.style_mut(role);
            s.bg = Ink::Index(match role {
                Caret | Focus | FocusMatch | Pressed => 54,
                Panel | Hover => 254,
                _ => 231,
            });
            s.fg = Ink::Index(match role {
                Caret | Focus | FocusMatch | Pressed => 231,
                Diagnostic | Alert | Error | Series3 => 124,
                Literal | Success | Series2 => 22,
                Comment | Gutter | Border | Grid | Disabled | Muted => 240,
                Series4 | Keyword | Accent | Active | Info | Match | Code | Series1 | Changed => 54,
                _ => 234,
            });
        }
        d
    }

    /// Read the style of a role.
    pub fn style(&self, role: Role) -> Style {
        self.styles[role as usize]
    }

    /// Override a role in an owned snapshot.
    pub fn style_mut(&mut self, role: Role) -> &mut Style {
        &mut self.styles[role as usize]
    }

    /// Resolve once per palette change. Keep focus visible on color collisions.
    pub fn resolve(&self, depth: Depth) -> Self {
        let mut d = self.clone();
        for role in Role::ALL {
            let s = d.style_mut(role);
            s.fg = s.fg.resolve(depth);
            s.bg = s.bg.resolve(depth);
            if s.fg == s.bg && s.fg != Ink::Default {
                s.fg = Ink::Index(if s.bg.contrast(Ink::Index(0)).unwrap_or_default() > 4.5 {
                    0
                } else {
                    15
                });
            }
            if depth == Depth::Mono {
                let mono = Theme::Mono.paint(role);
                s.reverse = mono.reverse;
                s.bold |= mono.bold;
                s.underline |= mono.underline;
            }
        }
        d
    }

    /// Roles below a requested ratio. Unknown terminal colors are excluded.
    pub fn low_contrast(&self, minimum: f64) -> Vec<Role> {
        Role::ALL
            .into_iter()
            .filter(|&r| {
                let s = self.style(r);
                s.fg.contrast(s.bg).is_some_and(|c| c < minimum)
            })
            .collect()
    }
}

#[test]
fn resolution_preserves_selection_and_limits_indices() {
    assert_eq!(
        Ink::Rgb(0, 0, 0).contrast(Ink::Rgb(255, 255, 255)),
        Some(21.0)
    );
    for theme in Theme::ALL {
        let design = Design::from(theme);
        assert!(design.resolve(Depth::Mono).style(Role::Focus).reverse);
        for role in Role::ALL {
            let resolved = design.resolve(Depth::Ansi16).style(role);
            assert!(matches!(resolved.fg, Ink::Default | Ink::Index(0..=15)));
        }
    }
    assert_eq!(Ink::Rgb(255, 0, 0).resolve(Depth::Indexed), Ink::Index(196));
    assert!(Design::paper().low_contrast(3.0).is_empty());
}

/// Orthogonal interaction states. Keep validation and hit indicators through focus.
#[derive(Default, Clone, Copy, Debug)]
pub struct State {
    /// Unavailable controls cannot look pressed.
    pub disabled: bool,
    /// Keyboard or selected item.
    pub focused: bool,
    /// Hovering pointer.
    pub hovered: bool,
    /// Active gesture.
    pub pressed: bool,
    /// Search highlight.
    pub matched: bool,
    /// Validation failed.
    pub invalid: bool,
}
impl State {
    /// Resolve visual precedence without modifying the saved palette.
    pub fn role(self, base: Role) -> Role {
        use Role::*;
        if self.disabled {
            Disabled
        } else if self.focused && (self.matched || self.invalid) {
            FocusMatch
        } else if self.pressed {
            Pressed
        } else if self.focused {
            Focus
        } else if self.invalid {
            Diagnostic
        } else if self.matched {
            Match
        } else if self.hovered {
            Hover
        } else {
            base
        }
    }
}
#[test]
fn combined_states_survive_monochrome() {
    let role = State {
        invalid: true,
        focused: true,
        ..Default::default()
    }
    .role(Role::Body);
    let design = Design::paper().resolve(Depth::Mono);
    assert!(design.style(role).underline && design.style(role).reverse);
    assert!(design.style(Role::Caret).reverse);
}
