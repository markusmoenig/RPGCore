use image::RgbaImage;
use rpg_color::{fx::*, palette};
use std::collections::BTreeMap;

#[test]
fn overrides_use_source_pixels_and_keep_alpha_and_frame_boundaries() {
    let pixels = vec![1, 2, 3, 0, 1, 2, 3, 128, 4, 5, 6, 255, 1, 2, 3, 255];
    let source = RgbaImage::from_raw(4, 1, pixels.clone()).unwrap();
    let mut display = palette::remap_atlas(&source, &[0, 0xffffff]);
    let rules = BTreeMap::from([(0x010203, 0xaabbcc)]);
    palette::recolor_frame(&source, &mut display, [0, 0, 3, 1], &rules);
    assert_eq!(
        display.as_raw(),
        &[1, 2, 3, 0, 170, 187, 204, 128, 0, 0, 0, 255, 0, 0, 0, 255]
    );
    assert_eq!(source.as_raw(), &pixels);
    assert_eq!(palette::remap_atlas(&source, &[]), source);
}

#[test]
fn imported_palette_keeps_credit_and_swatch_order() {
    let p = palette::parse_lospec_palette(
        br##"{"title":"Ink","userName":"Author","colors":["#221144","ffaa00"]}"##,
    )
    .unwrap();
    assert_eq!(p.author, "Author");
    assert_eq!(p.colors, [0x221144, 0xffaa00]);
    assert_eq!(
        palette::PaletteMatcher::new(&p.colors).nearest(0x231143),
        0x221144
    );
    assert!(palette::parse_lospec_palette(br#"{"name":"broken","colors":["fff"]}"#).is_none());
}

#[test]
fn grade_references_survive_duplication_and_serialization() {
    let mut effects = Library::<[u32; 2]>::default();
    let id = effects.duplicate(2);
    assert_eq!(id, CUSTOM);
    effects.active = id;
    effects.recolors.insert([17, 1], BTreeMap::from([(1, 2)]));
    effects.custom.get_mut(&id).unwrap().values[1] = 250;
    let row = effects.get(id).unwrap().row(1.5, 4);
    assert_eq!(row[0], [4., 1., 0., 0.]);
    assert_eq!(row[1][2], 2.);
    assert_eq!(effects.get(2).unwrap().values[1], 82);
    let saved = serde_json::to_vec(&effects).unwrap();
    assert_eq!(
        serde_json::from_slice::<Library<[u32; 2]>>(&saved).unwrap(),
        effects
    );
}
