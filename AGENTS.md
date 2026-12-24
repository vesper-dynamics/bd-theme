# Working on bd-theme

Provide stable visual roles independently of the renderer.

1. Check `git status -sb`, recent commits and [HANDOFF.md](HANDOFF.md). Preserve local work.
2. Start in [src/lib.rs](src/lib.rs) and [src/lib.rs](src/lib.rs). Read [ownership](docs/architecture.md) when the change touches another subsystem. Keep requests narrow and examples synthetic.
3. Keep saved lowercase theme identifiers stable. Monochrome must convey selection and errors without color. Never overwrite the saved theme to satisfy a temporary environment override.
4. Keep modules focused. Use a `//!` ownership header, Rustdoc for public APIs, blank lines between decisions and comments explaining constraints or unusual behavior. Format with Rustfmt.
5. Run `./scripts/check`. Check callers for changed behavior and document any missed coverage. Never collect credentials, personal logs or session material as test data.
6. Review the staged diff. Include `Agent:` and `Requested-by:` trailers on each commit. Keep commits local unless publishing is explicitly requested.

Next design question — Check light and dark palette contrast on physical terminals with remapped palettes and in monochrome.
