# bd-theme

<img align="right" src="assets/repo-mark.svg" alt="bd-theme repository mark: semantic palette swatches" width="96" height="96">

Provide stable visual roles independently of the renderer.

[Build & run](#try-it) · [Checks](scripts/check) · [Development checkpoint](HANDOFF.md) · [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon)

Theme::ALL lists thirteen stable identities, including monochrome. Vesper is the default. resolve(true) yields Mono. colors returns optional indexed foreground, background, selection, accent, highlight, muted and alert values. A renderer supplies typography and emphasis.

## Built-in palettes

- **Dark:** Vesper, Aurora, Ember, Matrix, Obsidian, Ocean, Forest, Rose, Solar, Midnight.
- **Light:** Dawn (warm ivory) and Arctic (cool white). The existing `Design::paper()` preset remains available.
- **Mono:** terminal defaults and non-color emphasis.

All eight added identities resolve the full semantic role set, including explicit raised surfaces and light-theme status inks. New palettes meet 4.5:1 nominal text contrast across every role. Use lowercase names in settings and `extends` in custom palette files.

## Try it

Use Rust 1.100.1 on Linux. This crate builds independently and has no Baby Dragon dependencies. The development version is unpublished. For a local application, add this checkout with `cargo add --path ../bd-theme`.

```sh
cargo run --locked --example basic
cargo test --locked --all-features
./scripts/check
```

Read the [working example](examples/basic.rs), [architecture](docs/architecture.md) or [current checkpoint](HANDOFF.md). Run `cargo doc --locked --no-deps --all-features` for the public API.

## Contract

Keep saved lowercase theme identifiers stable. Monochrome must convey selection and errors without color. Never overwrite the saved theme to satisfy a temporary environment override.

## Portable text styles

Use `Theme::NAMES` in command choices, `name.parse::<Theme>()` to resolve a selection and `theme.next()` to cycle. Apply `resolve(no_color)` at draw time to preserve the selected preference. `theme.paint(Role::FocusMatch)` supplies foreground, background and emphasis for a highlighted match on the selected row. All 30 roles are independent of terminal I/O. Monochrome uses reverse focus and underlined matches.

## Design snapshots

`Design::from(Theme::Vesper)` and `Design::paper()` supply dark and light styles. Call `resolve(Depth::Ansi16)`, `Indexed`, `TrueColor` or `Mono` once per display change. `low_contrast` reports nominal foreground/background pairs under a chosen ratio. Remapped slots and terminal defaults need visual testing.

Enable `files` to parse a host-supplied JSON object or TOML document under 64 KiB. See [dusk.toml](examples/dusk.toml). `extends` is a built-in name or `paper`. Optional `foreground` and `background` maps take names from `Role::ALL` and string values `#RRGGBB`, `0` through `255`, or `default`. Set `border` to none, square, rounded, heavy, double or ascii, `padding` to 0–8 and `ascii` or `reduced_motion` to a boolean. Parse a new snapshot before replacing a working design.

## Interactive states and documents

`State::role(base)` combines focus, matches, hover, press, invalid and disabled cues before resolving colors. Use `Gutter`, `Keyword`, `Literal`, `Comment`, `Diagnostic` and `Caret` for documents. Plots can use `Series1` through `Series4`. The optional `bold`, `underline` and `reverse` tables accept booleans keyed by role name. Monochrome resolution restores selection and diagnostic cues.

```toml
extends = "vesper"
[foreground]
keyword = "#c7a8ff"
[underline]
diagnostic = true
```

## Shared appearance setting

Enable the optional `settings` feature for `settings::ThemeStore`. It reads
`$XDG_CONFIG_HOME/baby-dragon/settings.json` (default:
`~/.config/baby-dragon/settings.json`), a bounded JSON object with e.g.
`{"theme":"ocean","ui_font_scale":125}`. The optional integer percentage
`ui_font_scale` is validated from 80–150 and defaults to 100 in consuming
GUIs; old palette-only files remain valid. `read_appearance` reads both known
fields, and `write_font_scale` atomically updates only scale. Only an explicit
selection writes it. Writers cooperate
through a nonblocking file lock, preserve unknown fields and atomically replace
the file. Malformed, symlinked or contended settings are not overwritten.
Mono remains a local override rather than a shared GUI palette.
