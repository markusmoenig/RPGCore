use rpg_color::{
    output::*,
    palette::{PRESETS, Palette, PaletteMatcher},
};
fn mono() -> Output {
    Output {
        palette: Some(Palette {
            name: "Paper".into(),
            author: String::new(),
            colors: vec![0, 0xffffff],
        }),
        ..Default::default()
    }
}

#[test]
fn nearest_uses_the_artwork_metric_and_preserves_exact_inks() {
    for preset in PRESETS {
        let matcher = PaletteMatcher::new(preset.colors);
        let settings = Output {
            palette: Some(preset.palette()),
            ..Default::default()
        };
        let map = settings.mapper();
        for c in (0..=0xffffff).step_by(10007) {
            assert_eq!(map.map(c, [0, 0]), matcher.nearest(c));
        }
        for mode in Dither::ALL {
            let map = Output {
                dither: mode,
                ..settings.clone()
            }
            .mapper();
            for &c in preset.colors {
                assert_eq!(map.map(c, [0, 0]), c);
            }
        }
    }
}

#[test]
fn ordered_patterns_tile_scale_and_stay_in_palette() {
    let mut cfg = mono();
    for mode in [Dither::Bayer2, Dither::Bayer4, Dither::Bayer8] {
        cfg.dither = mode;
        cfg.scale = 3;
        let side = mode.side();
        let map = cfg.mapper();
        let mut white = 0;
        for y in 0..side {
            for x in 0..side {
                let a = map.map(0x636363, [3 * x, 3 * y]);
                assert!(a == 0 || a == 0xffffff);
                white += u32::from(a != 0);
                assert_eq!(
                    a,
                    map.map(0x636363, [3 * (x + side) + 2, 3 * (y + side) + 1])
                );
            }
        }
        assert_eq!(white, side * side / 2);
    }
    cfg.amount = 0;
    let map = cfg.mapper();
    for x in 0..8 {
        assert_eq!(map.map(0x636363, [x, 0]), map.map(0x636363, [0, 0]));
    }
}

#[test]
fn bypass_blending_validation_and_duplicate_inks() {
    let rgb = 0x4080c0;
    let mut cfg = Output::default();
    assert_eq!(cfg.mapper().map(rgb, [0, 0]), rgb);
    cfg = mono();
    cfg.palette.as_mut().unwrap().colors = vec![0, 0];
    cfg.dither = Dither::Bayer8;
    cfg.strength = 50;
    assert_eq!(cfg.mapper().map(rgb, [0, 0]), 0x204060);
    cfg.strength = 0;
    assert_eq!(cfg.mapper().map(rgb, [0, 0]), rgb);
    cfg.strength = 100;
    cfg.palette.as_mut().unwrap().colors = vec![0xabcdef; MAX_COLORS];
    assert_eq!(cfg.mapper().map(rgb, [0, 0]), 0xabcdef);
    cfg.palette.as_mut().unwrap().colors.push(1);
    assert!(!cfg.valid());
    assert_eq!(cfg.mapper().map(rgb, [0, 0]), rgb);
    assert!(!Output { scale: 0, ..mono() }.valid());
    let saved = serde_json::to_vec(&mono()).unwrap();
    assert_eq!(mono(), serde_json::from_slice(&saved).unwrap());
}
