//! Minimal standalone use of bd-theme.
use bd_theme::Theme;

fn main() {
    let theme = Theme::default().resolve(std::env::var_os("NO_COLOR").is_some());
    println!("{theme:?} {:?}", theme.colors());
}
