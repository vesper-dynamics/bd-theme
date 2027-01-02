# bd-theme · handoff

## True now

- Defines stable roles, palettes, cached ANSI foreground cues (`Theme::ansi_fg`), `no_color()`, font scale and the wallpaper preference.
- `Theme::PRODUCT_DEFAULT` is Dragon; `resolve_user_theme` resolves monochrome, explicit overrides, saved shared appearance and the product default in order.
- `Theme::design(Depth::from_colors(n))` gives a terminal its complete appearance; `Depth::Mono` covers `NO_COLOR`.
- The built-in 4K wallpaper is embedded behind the `wallpaper` feature, so terminal consumers enabling `settings` do not embed it.
- `SettingsError`, `DesignError` and `UnknownTheme` are the only public errors. `SettingsError` separates a bad request, a damaged settings file, a stale review and a busy lock.
- A changed or replaced wallpaper file is refused before its bytes are read.

## Broken or untested

- Contrast is unchecked on physical terminals with remapped palettes and in monochrome.

## Next

- Run that contrast check for light and dark palettes.
