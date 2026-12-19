# RPGCore

Shared Rust libraries for RPG creation tools. The workspace builds independently of any editor or game.

## rpg-color

- Match RGB colors in OKLab, import Lospec JSON and map a source atlas while preserving alpha.
- Apply per-brush overrides to caller-supplied frame rectangles. Match source colors before automatic mapping.
- Store named color grades and custom effects with stable numeric IDs. The host chooses its brush key type.
- Supply the WGSL `fx_param` function for your bindings and include `rpg_color::GRADE_WGSL`. Each grade occupies one row of eight four-component values in the host's buffer or texture. Call `grade_pixels` with a one-based row ID. Zero bypasses grading.

The host handles file access, networking, undo, animation timing, scene lighting and user interface. No GPU is required to run the library tests.

Run `cargo test --workspace --locked` from this directory.

### Output palettes

Use `output::Output` for a final display palette after lighting, fog and effects, before the interface and display transfer. The default bypasses the pass. Supply up to 256 swatches. Strength 100 always emits a palette color. Lower values blend the chosen ink with the input. Ordered dithering uses a fixed Bayer pattern, an adjustable amount and a scale in physical pixels. It projects the source onto the two nearest distinct OKLab colors.

For a software renderer, cache `settings.mapper()` and call `mapper.map(rgb, [x, y])` on 24-bit RGB. Preserve alpha separately. Rebuild the mapper after a settings change.

For WGSL, include `rpg_color::OUTPUT_WGSL` and provide a function named `output_swatch(index: u32) -> vec4f` that reads `settings.table()` from an array of 256 vec4f entries. Upload the table when the palette changes. Pass `settings.params()` as a vec4u and `settings.dither.side()` as a u32. Call `output_pixels(rgb, pixel_xy, params, side)` using display-space RGB and unsigned pixel coordinates. The host chooses the bindings and which layers to process.

## rpg-visual

Store a MapVisual per map and resolve its optional style ID against the project default. The destination chooses the entry transition. To replay an entry, sample a Timeline with the world timestamp, mix the two views by the returned weight, then overlay the fade color with the returned opacity. Instant changes complete on the start tick.

WorldClock provides a shared time of day with a configurable rate. Sample it with the same simulation timestamps as the transitions. Use daylight on outdoor maps for dawn and dusk. The library needs no renderer, wall clock or network connection. Hosts own the style assets, event delivery and gameplay rules.
