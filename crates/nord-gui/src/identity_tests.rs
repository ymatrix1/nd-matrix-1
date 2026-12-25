//! Visual identity guard (D251): the default look must stay a neutral, non-red ND Matrix 1 design.

use crate::baked::{BAKED_PLATE_2X_PNG, BAKED_SPRITES_4X_PNG};
use crate::modern_ui::theme::{
    m1_window_icon, ACCENT_PIANO, BG_APP, BG_CHASSIS, BG_INSET, BG_SURFACE, BG_SURFACE_2,
};
use egui::Color32;

/// A colour is "red dominant" when its red channel leads both others by 1.8x.
fn red_dominant(r: u8, g: u8, b: u8) -> bool {
    r > 90 && f32::from(r) > 1.8 * f32::from(g.max(b))
}

fn token_red_dominant(c: Color32) -> bool {
    red_dominant(c.r(), c.g(), c.b())
}

/// Share of opaque pixels of an embedded PNG that are red dominant.
fn red_fraction(png: &[u8]) -> f32 {
    let img = image::load_from_memory(png).expect("valid PNG").to_rgba8();
    let (mut red, mut opaque) = (0_u64, 0_u64);
    for p in img.pixels() {
        if p[3] > 200 {
            opaque += 1;
            if red_dominant(p[0], p[1], p[2]) {
                red += 1;
            }
        }
    }
    assert!(opaque > 0, "PNG has no opaque pixels");
    red as f32 / opaque as f32
}

#[test]
fn surface_tokens_are_not_red() {
    for (name, c) in [
        ("BG_APP", BG_APP),
        ("BG_CHASSIS", BG_CHASSIS),
        ("BG_SURFACE", BG_SURFACE),
        ("BG_SURFACE_2", BG_SURFACE_2),
        ("BG_INSET", BG_INSET),
        ("ACCENT_PIANO", ACCENT_PIANO),
    ] {
        assert!(!token_red_dominant(c), "{name} is red dominant: {c:?}");
    }
}

#[test]
fn chassis_is_a_dark_cool_surface() {
    for c in [BG_APP, BG_CHASSIS, BG_SURFACE, BG_SURFACE_2, BG_INSET] {
        assert!(c.b() > c.r(), "{c:?} is not cool");
    }
}

#[test]
fn window_icon_is_not_red_dominant() {
    let icon = m1_window_icon();
    let mut red = 0_u64;
    let mut opaque = 0_u64;
    for px in icon.rgba.as_chunks::<4>().0 {
        if px[3] > 200 {
            opaque += 1;
            if red_dominant(px[0], px[1], px[2]) {
                red += 1;
            }
        }
    }
    assert!(opaque > 0);
    assert!((red as f32 / opaque as f32) < 0.05);
}

#[test]
fn baked_plate_and_sprites_have_no_red_chassis() {
    let plate = red_fraction(BAKED_PLATE_2X_PNG);
    assert!(plate < 0.002, "plate red fraction {plate}");
    let sprites = red_fraction(BAKED_SPRITES_4X_PNG);
    assert!(sprites < 0.002, "sprite atlas red fraction {sprites}");
}

#[test]
fn red_detector_flags_the_old_chassis_and_passes_the_new_one() {
    assert!(red_dominant(0x8E, 0x1B, 0x1F));
    assert!(!red_dominant(0x10, 0x13, 0x1A));
}
