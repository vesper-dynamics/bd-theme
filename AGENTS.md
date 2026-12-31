# Working on bd-theme

Provide stable visual roles independently of the renderer.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

**Start in** [src/roles.rs](src/roles.rs), then [src/design.rs](src/design.rs) and [src/settings.rs](src/settings.rs); [ownership](docs/architecture.md).

**Rules here**

- Keep saved lowercase theme identifiers stable.
- Monochrome must convey selection and errors without color.
- Never overwrite the saved theme to satisfy a temporary environment override.
