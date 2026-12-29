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

/// The top bar is its own band: apart from the ribbon below it, without glaring, and its text
/// stays readable. Muted text is only used for the pill's tag and chevron, so 3:1.
#[test]
fn the_top_bar_has_its_own_readable_tone() {
    let [r, g, b] = [16, 8, 0].map(|shift| (crate::modern_ui::theme::LIGHT_TOP_BAR >> shift) as u8);
    let light = (
        "light mode",
        Color32::from_rgb(r, g, b),
        Color32::from_rgb(0xf1, 0xf5, 0xf9),
        [
            (Color32::from_rgb(0x0f, 0x17, 0x2a), 4.5),
            (Color32::from_rgb(0x47, 0x55, 0x69), 4.5),
        ]
        .to_vec(),
    );
    let styles = ALL.iter().map(|s| {
        let c = s.colors;
        let text = [(c.text, 4.5), (c.text_2, 4.5), (c.text_muted, 3.0)].to_vec();
        (s.id, c.top_bar, c.ribbon, text)
    });
    for (id, bar, ribbon, text) in styles.chain([light]) {
        let step = contrast(bar, ribbon);
        assert!((1.12..=1.6).contains(&step), "{id}: step {step}");
        for (fg, min) in text {
            let got = contrast(fg, bar);
            assert!(got >= min, "{id}: {fg:?} {got}");
        }
    }
}
