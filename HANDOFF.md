# bd-theme · handoff

Updated 2026-12-31.

## True now

- Defines stable roles, palettes, font scale and the wallpaper preference.
- `Theme::PRODUCT_DEFAULT` is Dragon; explicit saved choices always win.
- The built-in 4K wallpaper is embedded here, so the shell needs no file path.
- A changed or replaced wallpaper file is refused before its bytes are read.

## Broken or untested

- Contrast is unchecked on physical terminals with remapped palettes and in monochrome.

## Next

- Run that contrast check for light and dark palettes.
