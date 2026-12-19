// Project-owned looks. Node references are numeric so renaming a look is harmless.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

pub type FxId = u32;
pub const CUSTOM: FxId = 100;
pub const MAX_STACK: usize = 16;
pub const ROW_SIZE: usize = 8;
pub type Row = [[f32; 4]; ROW_SIZE];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grade {
    pub name: String,
    // Hue, saturation, brightness, contrast, gamma, black level, tint amount,
    // shadows, midtones, highlights, grayscale, sepia, invert, posterize, vintage.
    pub values: [i16; 15],
    pub colors: [u32; 4],
}

impl Default for Grade {
    fn default() -> Self {
        Self {
            name: "Classic".into(),
            values: [0, 100, 0, 100, 100, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            colors: [0xfcb457, 0x183044, 0xffd5a6, 0xffebcd],
        }
    }
}

pub const FIELDS: [(&str, i16, i16); 15] = [
    ("Hue", -180, 180),
    ("Saturation", 0, 200),
    ("Brightness", -100, 100),
    ("Contrast", 0, 200),
    ("Gamma", 25, 250),
    ("Black level", 0, 100),
    ("Tint", 0, 100),
    ("Shadows", 0, 100),
    ("Midtones", 0, 100),
    ("Highlights", 0, 100),
    ("Grayscale", 0, 100),
    ("Sepia", 0, 100),
    ("Invert", 0, 100),
    ("Posterize", 0, 32),
    ("Vintage", 0, 100),
];

pub static PRESETS: LazyLock<Vec<Grade>> = LazyLock::new(|| {
    let mut grades = vec![Grade::default()];
    for (name, fields, colors) in [
        ("Vintage", &[(14, 100)][..], &[][..]),
        (
            "Dusk",
            &[(1, 82), (2, -7), (6, 16), (7, 48), (9, 35)],
            &[(0, 0x963959), (1, 0x231943), (3, 0xffac53)],
        ),
        (
            "Moonlight",
            &[(1, 35), (2, -9), (6, 22), (7, 56), (9, 54)],
            &[(0, 0x294894), (1, 0x101129), (3, 0x9edcff)],
        ),
        ("Grayscale", &[(10, 100)], &[]),
        ("Sepia", &[(11, 100)], &[]),
        (
            "Underwater",
            &[(1, 68), (6, 34), (7, 62), (9, 50)],
            &[(0, 0x00859a), (1, 0x001f35), (3, 0x74ffed)],
        ),
        ("Spectral", &[(10, 90), (12, 65), (6, 35)], &[(0, 0x62ffc5)]),
    ] {
        let mut grade = Grade {
            name: name.into(),
            ..Grade::default()
        };
        for &(i, v) in fields {
            grade.values[i] = v;
        }
        for &(i, c) in colors {
            grade.colors[i] = c;
        }
        grades.push(grade);
    }
    grades
});

pub type Recolors<K> = BTreeMap<K, BTreeMap<u32, u32>>;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    default,
    bound(serialize = "K: Serialize", deserialize = "K: Deserialize<'de>")
)]
pub struct Library<K: Ord> {
    pub active: FxId,
    #[serde(with = "pairs")]
    pub recolors: Recolors<K>,
    pub custom: BTreeMap<FxId, Grade>,
    pub next: FxId,
}

impl<K: Ord> Default for Library<K> {
    fn default() -> Self {
        Self {
            active: 0,
            recolors: BTreeMap::new(),
            custom: BTreeMap::new(),
            next: 0,
        }
    }
}

impl<K: Ord> Library<K> {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn get(&self, id: FxId) -> Option<&Grade> {
        PRESETS.get(id as usize).or_else(|| self.custom.get(&id))
    }
    pub fn ids(&self) -> impl Iterator<Item = FxId> + '_ {
        (0..PRESETS.len() as FxId).chain(self.custom.keys().copied())
    }
    pub fn duplicate(&mut self, id: FxId) -> FxId {
        let mut grade = self.get(id).cloned().unwrap_or_default();
        let id = self.next.max(CUSTOM).max(
            self.custom
                .keys()
                .next_back()
                .copied()
                .unwrap_or_default()
                .saturating_add(1),
        );
        grade.name = format!("{} {}", grade.name, id - CUSTOM + 1);
        self.custom.insert(id, grade);
        self.next = id.saturating_add(1);
        id
    }
}

fn color(rgb: u32, amount: f32) -> [f32; 4] {
    [
        (rgb >> 16 & 255) as f32 / 255.,
        (rgb >> 8 & 255) as f32 / 255.,
        (rgb & 255) as f32 / 255.,
        amount,
    ]
}

impl Grade {
    // One row per grade and strength in the GPU program texture.
    pub fn row(&self, strength: f32, next: u32) -> Row {
        let mut row = Row::default();
        let f = |i: usize| self.values[i].clamp(FIELDS[i].1, FIELDS[i].2) as f32;
        let hue = f(0).to_radians();
        row[0] = [next as f32, strength.clamp(0., 1.), 0., f(13)];
        row[1] = [hue.cos(), hue.sin(), f(1) / 100., f(2) / 100.];
        row[2] = [f(3) / 100., 100. / f(4), f(5) / 100., f(10) / 100.];
        row[3] = [f(11) / 100., f(12) / 100., f(14) / 100., 0.];
        for i in 0..4 {
            row[4 + i] = color(self.colors[i], f(6 + i) / 100.);
        }
        row
    }
}

// A sequence of pairs allows structured brush keys in JSON.
mod pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<K: Ord + Serialize, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(map)
    }

    pub fn deserialize<
        'de,
        K: Ord + Deserialize<'de>,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    >(
        deserializer: D,
    ) -> Result<BTreeMap<K, V>, D::Error> {
        Vec::<(K, V)>::deserialize(deserializer).map(|entries| entries.into_iter().collect())
    }
}
