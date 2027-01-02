# Change history

## 0.6.0 · Unreleased

Errors are typed, so a caller can tell a conflict from a busy lock or a damaged file. Names, stored settings and behavior are unchanged. There are no compatibility aliases.

Fix a program started while settings were being saved keeping them locked, which made later changes fail as `Busy`.

| 0.5 | 0.6 |
| --- | --- |
| `ThemeStore`, `WallpaperCandidate`, `WallpaperFile` and `read_bundle_manifest` return `io::Error` | `settings::SettingsError` |
| `io::ErrorKind::InvalidData` | `Invalid`, `Malformed` or `Conflict` |
| `io::ErrorKind::Other` from a contended lock | `Busy` |
| `Design::parse` returns `&'static str` | `DesignError` |
| `<Theme as FromStr>::Err` is `&'static str` | `UnknownTheme` |

## 0.5.0 · 2027-01-02 · unreleased

Add `Depth::from_colors` and `Theme::design(depth)`, so terminal applications resolve color depth and monochrome in one call.

## Expanded palettes · 2026-12-26

Add Obsidian, Dawn, Ocean, Forest, Rose, Solar, Arctic and Midnight. Preserve the original identifiers, colors and monochrome behavior; verify all 30 new role pairs at 4.5:1 nominal contrast.

## 0.5.0-dev · 2026-12-17 · unreleased

Extend the design to 30 stable role names with editor cues, a fourth chart series, boolean emphasis overrides and combined interaction state.

Add 23 semantic roles, light and dark designs, RGB, indexed and monochrome resolution, contrast checks and optional JSON and TOML configuration.

## 0.5.0-dev · 2026-12-16 · unreleased

- Added portable role styling, monochrome focus and match emphasis, stable command names and runtime theme cycling.

Derived from the tracked Weft source at `9ec77472c43c595b4a873b20128f6551098765f3`. Earlier history remains in the original repository.

Theme::ALL lists five identities. Vesper is the default. resolve(true) yields Mono. colors returns optional indexed foreground, background, selection, accent, highlight, muted and alert values. A renderer supplies typography and emphasis.
