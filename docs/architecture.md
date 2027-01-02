# Theme ownership

Theme::ALL lists sixteen stable identities, including monochrome. Theme::PRODUCT_DEFAULT, Dragon, is the default for graphical and terminal applications with no saved or explicit choice; Theme::default() stays Vesper for stored settings. Existing lowercase identities are unchanged. resolve(true) yields Mono. colors returns optional indexed foreground, background, selection, accent, highlight, muted and alert values. A renderer supplies typography and emphasis.

## Invariant

Keep saved lowercase theme identifiers stable. Monochrome must convey selection and errors without color. Never overwrite the saved theme to satisfy a temporary environment override.

## Change one behavior

Start with [src/lib.rs](../src/lib.rs). Reproduce it in [src/lib.rs](../src/lib.rs) before changing the implementation. Run `cargo run --locked --example basic` for a small working example.

Direct sibling dependencies in the manifest — None. Other packages resolve through Cargo.lock.

## Portable text styles

[roles.rs](../src/roles.rs) owns stable names, cycling and style resolution. Keep `ALL`, `NAMES`, the enum order and serialized names aligned. The renderer translates optional indexed colors and emphasis into its own style type. Focus remains visible without color.

## Current integration

Use [design.rs](../src/design.rs) to resolve roles and [files.rs](../src/files.rs) for explicit configuration. Exercise `cargo run --locked --features files --example palette`. The gallery keeps the previous snapshot on reload errors.
