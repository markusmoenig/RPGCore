//! Palette matching, artwork recoloring and composable GPU color grades.
//! The host supplies its own brush IDs, frame layout, and GPU bindings.
pub mod fx;
pub mod palette;

/// WGSL for grade_pixels(base, first). The host defines
/// `fn fx_param(row: i32, col: i32) -> vec4f` to read a packed [fx::Row].
/// Row references start at one. Zero is the identity/end of the chain.
pub const GRADE_WGSL: &str = include_str!("grade.wgsl");

pub mod output;

/// Final display-space palette and ordered dithering. The host provides
/// `output_swatch(index: u32) -> vec4f` and calls `output_pixels`.
pub const OUTPUT_WGSL: &str = include_str!("output.wgsl");
