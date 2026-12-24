//! Load a palette only when explicitly provided by the host.
use bd_theme::{Depth, Design};

fn main() {
    let design = Design::parse(include_str!("dusk.toml"));
    assert!(design.is_ok());
    if let Ok(d) = design {
        let _mono = d.resolve(Depth::Mono);
    }
}
