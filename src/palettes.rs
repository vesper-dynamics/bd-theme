//! Curated indexed palettes, including light surfaces and semantic status ink.
use crate::{Colors, Role, Theme};

#[derive(Clone, Copy)]
pub(crate) struct Curated {
    pub colors: Colors,
    panel: u8,
    raised: u8,
    success: u8,
    error: u8,
}

impl Curated {
    pub fn role(self, role: Role) -> (u8, u8) {
        use Role::*;
        let c = self.colors;
        let fg = match role {
            Body | Panel | Raised => c.foreground,
            Comment | Gutter | Border | Grid | Disabled | Muted => c.muted,
            Active | Accent | Info | Series1 | Hover => c.accent,
            Keyword | Series4 | Pressed | Changed | Code | Match | FocusMatch => c.highlight,
            Literal | Success | Series2 => self.success,
            Diagnostic | Error => self.error,
            Alert | Series3 => c.alert,
            Caret | Focus => c.selected.0,
        };
        let bg = match role {
            Focus | FocusMatch | Caret | Pressed => c.selected.1,
            Panel | Hover => self.panel,
            Raised => self.raised,
            _ => c.background,
        };
        (fg, bg)
    }
}

// Indexed colors are explicit: lighter or colored surfaces cannot safely be
// derived by adding one to an xterm index (and 255 would overflow).
pub(crate) const fn curated(theme: Theme) -> Option<Curated> {
    use Theme::*;
    let [
        foreground,
        background,
        panel,
        raised,
        focus,
        selected,
        accent,
        muted,
        highlight,
        alert,
        success,
        error,
    ] = match theme {
        Obsidian => [255, 232, 233, 235, 237, 255, 147, 249, 153, 222, 120, 210],
        Dawn => [235, 230, 255, 231, 224, 235, 54, 240, 88, 94, 22, 124],
        Ocean => [195, 17, 234, 235, 24, 195, 81, 152, 123, 222, 120, 210],
        Forest => [230, 232, 233, 234, 22, 230, 114, 150, 192, 222, 120, 210],
        Rose => [255, 233, 234, 235, 53, 255, 218, 182, 224, 222, 120, 210],
        Solar => [230, 233, 234, 235, 58, 230, 220, 180, 227, 222, 120, 210],
        Arctic => [234, 255, 254, 231, 153, 234, 24, 238, 18, 58, 22, 124],
        Midnight => [189, 17, 232, 234, 18, 189, 111, 146, 153, 222, 120, 210],
        Dark => [255, 233, 234, 235, 237, 255, 153, 249, 195, 222, 120, 210],
        Light => [234, 255, 254, 231, 153, 234, 25, 239, 19, 94, 22, 124],
        Dragon => [255, 232, 233, 234, 52, 255, 210, 249, 224, 222, 120, 217],
        _ => return None,
    };
    Some(Curated {
        colors: Colors {
            foreground,
            background,
            accent,
            muted,
            selected: (selected, focus),
            highlight,
            alert,
        },
        panel,
        raised,
        success,
        error,
    })
}

#[test]
fn curated_palettes_keep_every_role_readable() {
    use crate::{Depth, Design, Role};
    for theme in Theme::ALL {
        if curated(theme).is_some() {
            let design = Design::from(theme);
            assert!(
                design.low_contrast(4.5).is_empty(),
                "{theme:?}: {:?}",
                design.low_contrast(4.5)
            );
            let mono = design.resolve(Depth::Mono);
            assert!(mono.style(Role::FocusMatch).reverse && mono.style(Role::FocusMatch).underline);
        }
    }
}
