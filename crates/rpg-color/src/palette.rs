//! Opaque RGB swatches stored as 0xRRGGBB. Alpha stays with the source pixel.
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Palette {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    pub colors: Vec<u32>,
}

pub struct Preset {
    pub name: &'static str,
    pub author: &'static str,
    pub colors: &'static [u32],
}

impl Preset {
    pub fn palette(&self) -> Palette {
        Palette {
            name: self.name.into(),
            author: self.author.into(),
            colors: self.colors.to_vec(),
        }
    }
}

// https://lospec.com/palette-list/pico-8, /steam-lords, and /greyt-bit
pub const PRESETS: &[Preset] = &[
    Preset {
        name: "PICO-8",
        author: "Lexaloffle Games",
        colors: &[
            0x000000, 0x1d2b53, 0x7e2553, 0x008751, 0xab5236, 0x5f574f, 0xc2c3c7, 0xfff1e8,
            0xff004d, 0xffa300, 0xffec27, 0x00e436, 0x29adff, 0x83769c, 0xff77a8, 0xffccaa,
        ],
    },
    Preset {
        name: "Steam Lords",
        author: "Slynyrd",
        colors: &[
            0x213b25, 0x3a604a, 0x4f7754, 0xa19f7c, 0x77744f, 0x775c4f, 0x603b3a, 0x3b2137,
            0x170e19, 0x2f213b, 0x433a60, 0x4f5277, 0x65738c, 0x7c94a1, 0xa0b9ba, 0xc0d1cc,
        ],
    },
    Preset {
        name: "Greyt-bit",
        author: "Sam Keddy",
        colors: &[
            0x574368, 0x8488d3, 0xcfd3c1, 0xf8c868, 0x8ddb34, 0x69cfef, 0xd1b3ff, 0xff8e65,
        ],
    },
];

impl Palette {
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && !self.colors.is_empty()
            && self.colors.iter().all(|&color| color <= 0xffffff)
    }
}

pub fn remap_atlas(source: &RgbaImage, colors: &[u32]) -> RgbaImage {
    let mut output = source.clone();
    if colors.is_empty() {
        return output;
    }
    let palette = PaletteMatcher::new(colors);
    let mut mapped = HashMap::new();
    for pixel in output.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        if a == 0 {
            continue;
        }
        let key = u32::from_be_bytes([0, r, g, b]);
        let rgb = *mapped.entry(key).or_insert_with(|| palette.nearest(key));
        let [_, r, g, b] = rgb.to_be_bytes();
        pixel.0 = [r, g, b, a];
    }
    output
}

pub struct PaletteMatcher(Vec<(u32, [f32; 3])>);

impl PaletteMatcher {
    pub fn new(colors: &[u32]) -> Self {
        Self(colors.iter().map(|&rgb| (rgb, oklab(rgb))).collect())
    }

    pub fn nearest(&self, rgb: u32) -> u32 {
        nearest_swatch(rgb, self.0.iter().copied())
    }
}

pub fn readable_swatch(rgb: u32, palette: &[u32]) -> u32 {
    readable_swatch_matching(rgb, palette, |_| true)
}

pub fn readable_swatch_near_hue(rgb: u32, palette: &[u32]) -> u32 {
    let [_, a, b] = oklab(rgb);
    let chroma = a.hypot(b);
    readable_swatch_matching(rgb, palette, |[_, aa, bb]| {
        let candidate_chroma = aa.hypot(bb);
        candidate_chroma >= 0.05 && a * aa + b * bb >= 0.8 * chroma * candidate_chroma
    })
}

fn readable_swatch_matching(rgb: u32, palette: &[u32], matches: impl Fn([f32; 3]) -> bool) -> u32 {
    let candidates = palette.iter().copied().filter_map(|swatch| {
        let [r, g, b] = linear_rgb(swatch);
        // Keep text readable against the dark Play toolbar, including its translucent style.
        let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if luminance < 0.28 {
            return None;
        }
        let lab = oklab(swatch);
        matches(lab).then_some((swatch, lab))
    });
    nearest_swatch(rgb, candidates)
}

fn nearest_swatch(rgb: u32, candidates: impl Iterator<Item = (u32, [f32; 3])>) -> u32 {
    let [l, a, b] = oklab(rgb);
    let distance = |[ll, aa, bb]: [f32; 3]| (l - ll).powi(2) + (a - aa).powi(2) + (b - bb).powi(2);
    candidates
        .min_by(|(_, left), (_, right)| distance(*left).total_cmp(&distance(*right)))
        .map_or(rgb, |(swatch, _)| swatch)
}

pub fn linear_rgb(rgb: u32) -> [f32; 3] {
    let [_, r, g, b] = rgb.to_be_bytes();
    [r, g, b].map(|channel| {
        let v = f32::from(channel) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

pub(crate) fn oklab(rgb: u32) -> [f32; 3] {
    let [r, g, b] = linear_rgb(rgb);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

#[derive(Deserialize)]
struct LospecPalette {
    #[serde(alias = "title")]
    name: String,
    #[serde(alias = "userName")]
    author: Option<String>,
    colors: Vec<String>,
}

impl LospecPalette {
    fn into_palette(self) -> Option<Palette> {
        let colors = self
            .colors
            .iter()
            .map(|color| {
                let value = color.strip_prefix('#').unwrap_or(color);
                if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return None;
                }
                u32::from_str_radix(value, 16).ok()
            })
            .collect::<Option<Vec<_>>>()?;
        let palette = Palette {
            name: self.name,
            author: self.author.unwrap_or_default(),
            colors,
        };
        palette.valid().then_some(palette)
    }
}

pub fn parse_lospec_palette(bytes: &[u8]) -> Option<Palette> {
    serde_json::from_slice::<LospecPalette>(bytes)
        .ok()?
        .into_palette()
}

pub fn parse_suggestions(bytes: &[u8]) -> Option<Vec<Palette>> {
    #[derive(Deserialize)]
    struct Suggestions {
        data: Vec<LospecPalette>,
    }
    let result: Suggestions = serde_json::from_slice(bytes).ok()?;
    Some(
        result
            .data
            .into_iter()
            .filter_map(LospecPalette::into_palette)
            .collect(),
    )
}

/// Apply brush overrides to one frame *after* automatic palette mapping.
/// Always compare original RGB, even when several colors map to one swatch.
/// The source and display atlases must have matching dimensions.
pub fn recolor_frame(
    source: &RgbaImage,
    display: &mut RgbaImage,
    [x, y, width, height]: [u32; 4],
    rules: &BTreeMap<u32, u32>,
) {
    assert_eq!(source.dimensions(), display.dimensions());
    for j in y..y.saturating_add(height).min(source.height()) {
        for i in x..x.saturating_add(width).min(source.width()) {
            let [r, g, b, a] = source[(i, j)].0;
            if a != 0
                && let Some(to) = rules.get(&u32::from_be_bytes([0, r, g, b]))
            {
                display[(i, j)].0[..3].copy_from_slice(&to.to_be_bytes()[1..]);
            }
        }
    }
}
