//! Quantize display-space RGB after scene shading and before UI composition.
//! The host owns the bindings. See OUTPUT_WGSL and the workspace README.
use crate::palette::{Palette, oklab};
use serde::{Deserialize, Serialize};

pub const MAX_COLORS: usize = 256;
/// Each entry stores OKLab and an exact 24-bit RGB integer in the last float.
pub type Table = [[f32; 4]; MAX_COLORS];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dither {
    #[default]
    Off,
    Bayer2,
    Bayer4,
    Bayer8,
}
impl Dither {
    pub const ALL: [Self; 4] = [Self::Off, Self::Bayer2, Self::Bayer4, Self::Bayer8];
    pub fn side(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Bayer2 => 2,
            Self::Bayer4 => 4,
            Self::Bayer8 => 8,
        }
    }
}

/// Full strength restricts output to the palette even when dithering.
/// Amount controls the probability of using the adjacent ink. Scale is in pixels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Output {
    pub palette: Option<Palette>,
    pub strength: u8,
    pub dither: Dither,
    pub amount: u8,
    pub scale: u8,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            palette: None,
            strength: 100,
            dither: Dither::Off,
            amount: 100,
            scale: 1,
        }
    }
}

impl Output {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }

    pub fn valid(&self) -> bool {
        self.strength <= 100
            && self.amount <= 100
            && (1..=8).contains(&self.scale)
            && self
                .palette
                .as_ref()
                .is_none_or(|p| p.valid() && p.colors.len() <= MAX_COLORS)
    }

    /// Precompute palette coordinates only when the swatches change.
    pub fn table(&self) -> Table {
        let mut table = [[0.; 4]; MAX_COLORS];
        if let Some(p) = &self.palette {
            for (row, &rgb) in table.iter_mut().zip(&p.colors) {
                let [l, a, b] = oklab(rgb);
                *row = [l, a, b, rgb as f32];
            }
        }
        table
    }

    /// Swatch count, mix percent, dither percent, pixel scale. Invalid or
    /// missing palettes and zero strength bypass the entire pass.
    pub fn params(&self) -> [u32; 4] {
        if !self.valid() || self.strength == 0 {
            return [0; 4];
        }
        let count = self.palette.as_ref().map_or(0, |p| p.colors.len());
        [
            count as u32,
            self.strength.into(),
            self.amount.into(),
            self.scale.into(),
        ]
    }

    /// Reference implementation for software renderers. Cache the result of
    /// this call across frames and rebuild it when settings change.
    pub fn mapper(&self) -> Mapper {
        Mapper {
            table: self.table(),
            params: self.params(),
            side: self.dither.side(),
        }
    }
}

pub struct Mapper {
    table: Table,
    params: [u32; 4],
    side: u32,
}

impl Mapper {
    /// Map a single 0xRRGGBB pixel. Callers retain the source alpha.
    pub fn map(&self, rgb: u32, [x, y]: [u32; 2]) -> u32 {
        let [count, strength, amount, scale] = self.params;
        if count == 0 {
            return rgb;
        }
        let lab = oklab(rgb);
        let mut first = [0.; 4];
        let mut second = [0.; 4];
        let mut best = f32::MAX;
        let mut next = f32::MAX;
        for &row in &self.table[..count as usize] {
            let distance =
                (lab[0] - row[0]).powi(2) + (lab[1] - row[1]).powi(2) + (lab[2] - row[2]).powi(2);
            if distance < best {
                (second, next) = (first, best);
                (first, best) = (row, distance);
            } else if distance < next && row[3] != first[3] {
                (second, next) = (row, distance);
            }
        }
        let mut ink = first[3] as u32;
        if self.side > 0 && amount > 0 && next < f32::MAX {
            let mut length = 0.;
            let mut projection = 0.;
            for i in 0..3 {
                let d = second[i] - first[i];
                length += d * d;
                projection += (lab[i] - first[i]) * d;
            }
            let coverage = (projection / length.max(1e-12)).clamp(0., 0.5) * amount as f32 / 100.;
            let threshold = bayer(x / scale, y / scale, self.side);
            // Keep the two inks in the same order across their midpoint.
            let threshold = if first[3] < second[3] {
                threshold
            } else {
                1. - threshold
            };
            if threshold < coverage {
                ink = second[3] as u32;
            }
        }
        if strength == 100 {
            return ink;
        }
        let mut result = 0;
        for shift in [0, 8, 16] {
            let a = (rgb >> shift) & 255;
            let b = (ink >> shift) & 255;
            result |= ((a * (100 - strength) + b * strength + 50) / 100) << shift;
        }
        result
    }
}

fn bayer(mut x: u32, mut y: u32, side: u32) -> f32 {
    let mut rank = 0;
    for _ in 0..side.trailing_zeros() {
        rank = rank * 4 + ((x ^ y) & 1) * 2 + (y & 1);
        x >>= 1;
        y >>= 1;
    }
    (rank as f32 + 0.5) / (side * side) as f32
}
