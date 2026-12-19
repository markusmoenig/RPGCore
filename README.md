# RPGCore

Shared Rust libraries for RPG creation tools. The workspace builds independently of any editor or game.

## rpg-color

- Match RGB colors in OKLab, import Lospec JSON and map a source atlas while preserving alpha.
- Apply per-brush overrides to caller-supplied frame rectangles. Match source colors before automatic mapping.
- Store named color grades and custom effects with stable numeric IDs. The host chooses its brush key type.
- Supply the WGSL `fx_param` function for your bindings and include `rpg_color::GRADE_WGSL`. Each grade occupies one row of eight four-component values in the host's buffer or texture. Call `grade_pixels` with a one-based row ID. Zero bypasses grading.

The host handles file access, networking, undo, animation timing, scene lighting and user interface. No GPU is required to run the library tests.

Run `cargo test --workspace --locked` from this directory.
