use super::*;

fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio of two opaque colours.
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn styles_are_named_once_and_found_by_id() {
    for s in ALL {
        assert_eq!(Skin::by_id(s.id), Some(s));
        assert_eq!(ALL.iter().filter(|o| o.id == s.id).count(), 1);
    }
    assert_eq!(ALL[0].id, "current");
    assert!(Skin::by_id("nope").is_none());
}

#[test]
fn the_default_is_the_shipped_look() {
    assert_eq!(active(), Skin::CURRENT);
}

/// The options meet WCAG AA for body text; section names are large bold marks (3:1).
#[test]
fn the_options_keep_text_readable() {
    for s in &ALL[1..] {
        let c = s.colors;
        for bg in [c.surface, c.surface_2, c.top_bar] {
            assert!(contrast(c.text, bg) >= 4.5, "{}: text", s.id);
            assert!(contrast(c.text_2, bg) >= 4.5, "{}: secondary", s.id);
            for accent in [c.organ, c.piano, c.synth, c.fx] {
                assert!(
                    contrast(accent, bg) >= 3.0,
                    "{}: {accent:?} on {bg:?}",
                    s.id
                );
            }
        }
    }
}

/// A selected switch segment (`surface_3`) stands out from the inset it sits on.
#[test]
fn a_selected_segment_is_visible() {
    for s in ALL {
        let c = s.colors;
        assert!(contrast(c.surface_3, c.inset) >= 1.3, "{}", s.id);
    }
}
