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

## rpg-rules

The headless rules library handles progression, physical damage with an explicit percentile roll, inventory counts, spell cost checks and branch traversal. The host chooses stack identity, targeting, event vocabulary, time and persistence. The spell payment plan lists specific stacks so consuming a reagent preserves the other variants and their animation clocks.

The behavior module shares Next, Yes and No ports and wire edits with both makers. Validation checks connections, reachability and cycles, including branches that a playtest never visited. Hosts may use direct jumps when executing compiled graphs.

The encounter module supplies small serializable project definitions and separate player and fixture state. Validate rules and unique placement IDs at load time. Resolve range and visibility on the host. Apply interactions serially, then persist public fixtures and private player records together before replying. The library does not open sockets or load art.

Each behavior stores an independent EventGraph for each trigger. Node zero starts the selected event. IDs and layout positions are local to that graph. An empty event does nothing. Use Rules::execute with a host-supplied event, clock, random seed and resolved placement. A question or shop offer leaves all state unchanged. Replay the same request with the answers or purchase after validating the target again. Apply the reported world and presentation effects only after a successful commit. Award milestones are per player. Placement claims, reactions, movement routines and creature HP belong to the shared fixtures.

### Editable spells and scripted items

Use `rpg_rules::magic::Preset::ALL` as an optional catalog. A preset supplies its name, mana, minimum level and effect. Projects can keep their own IDs and icons. For example, `Preset::Heal.effect().initial_action()` produces `HealTarget(8)`. Fireball produces a strike with damage 12 and radius 0. Start a new spell with `SpellEffect::Script(aim)` and an empty graph.

- Map the initial action to a normal editable node. Resolve food and travel to your project’s item and location IDs. Keep edits in the project and fall back to the preset for untouched spells.
- Use `templates()` to offer compatible magic actions and `settings()` for numeric values and bounds. Validate with `allowed(target)` and `valid()` before applying the effect. The host resolves targets, checks visibility and supplies world operations. `PartyMagic::apply` handles timed party effects.
- For On Use and On Cast, call `activation::run` once after checking the target and cost. It follows the graph from node zero, records optional traces and runs callbacks against a draft. Use `Step::Continue` for ordinary outputs, `Step::Cancel` to reject a path or `Step::BuiltIn` for an item action that pays its own cost. Other completed paths invoke the payment callback once. Use `spell::payment` to recheck ingredients and mana against the draft.
- Store large collections in `shared::Shared` for copy-on-write. Queue messages, sounds and world edits in the draft. Apply external effects and advance the turn only on success. Cancellation and failures discard the draft. The optional trace remains available for debugging.

Hosts with editable spells can use `Rules::execute_with_cast` to handle a Cast card in a longer encounter. Run the spell against the supplied player and fixtures. Hold external side effects until the encounter succeeds without a pending question. `Rules::execute` keeps its existing single-effect implementation.

See [the activation tests](crates/rpg-rules/tests/activation.rs) for branching, late cancellation and payment examples. The encounter module’s existing single-effect spells remain available to hosts that have yet to adopt graphs.
