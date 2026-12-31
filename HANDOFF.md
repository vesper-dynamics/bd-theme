# bd-theme checkpoint · 2026-12-17

Extend the design to 30 stable role names with editor cues, a fourth chart series, boolean emphasis overrides and combined interaction state.

Use [design.rs](src/design.rs) to resolve roles and [files.rs](src/files.rs) for explicit configuration. Exercise `cargo run --locked --features files --example palette`. The gallery keeps the previous snapshot on reload errors.

**Development branch.** Provide stable visual roles independently of the renderer.

Read [src/lib.rs](src/lib.rs) for the current contract. Use `./scripts/check` for formatting, type checks, Clippy, tests, Rustdoc and the example. The ecosystem checkpoint tracks the separate archive consumer test.

Check [roles.rs](src/roles.rs) for portable styles. Compare the same role in Weft panels and bdprocess with and without `NO_COLOR`.

**Next investigation.** Check light and dark palette contrast on physical terminals with remapped palettes and in monochrome.

Wallpaper preference added independently of the existing palette/font scale
schema. Explicit reset is JSON null; selected image records path and exact
metadata identity plus reviewed dimensions. Bounded no-follow/nonblocking
Linux x86-64 reads and cheap verification reject stale/replaced files before
loading bytes. Atomic write compares the reviewed saved wallpaper and keeps
other fields unchanged. Strict check passes 14 tests including same-size,
same-mtime nanosecond ctime replacement refusal, special files/dimension
limits and stale setting preservation. Actual decoder checks live in GUI
consumers; no host wallpaper or user files tested.

## 2026-12-31 · Baby Dragon built-in product appearance

Added a separate stable `dragon` identity and `Theme::PRODUCT_DEFAULT`. Existing
saved identities (including Dark, Light and Vesper) and the independent
terminal default remain intact. The user-approved original 3840×2160 PNG
lives in `assets/wallpapers/baby-dragon-4k.png` and is exposed with exact
dimensions as a settings-feature constant. The shell can reference those
bytes without a runtime path, extra package, or mutable user settings file.
Strict palette contrast, stable-ID roundtrip, and PNG header/dimension/size
tests pass.
