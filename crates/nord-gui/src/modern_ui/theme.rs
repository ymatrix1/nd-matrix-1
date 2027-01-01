//! Modern dark pro-VST color tokens, egui visual styling, and procedural M1 icon.

use egui::{Color32, CornerRadius, Stroke, Style, Visuals};
use std::sync::atomic::{AtomicBool, Ordering};

pub mod skin;
pub mod tokens;

static LIGHT_MODE_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Dark text on light surfaces: the light mode, or a light style.
pub fn is_light_mode() -> bool {
    LIGHT_MODE_ACTIVE.load(Ordering::Relaxed) || skin::active().light
}

/// Whether the light mode (not a light style) is on.
pub fn light_mode_flag() -> bool {
    LIGHT_MODE_ACTIVE.load(Ordering::Relaxed)
}

/// The light mode's own palette, which replaces the surfaces and text of a dark style.
pub fn studio_light() -> bool {
    LIGHT_MODE_ACTIVE.load(Ordering::Relaxed) && !skin::active().light
}

/// The palette of the active style.
pub fn colors() -> skin::Palette {
    skin::active().colors
}

/// `light` in the light mode, else the style's `pick`.
fn mode(light: u32, pick: fn(&skin::Palette) -> Color32) -> Color32 {
    if studio_light() {
        Color32::from_rgb((light >> 16) as u8, (light >> 8) as u8, light as u8)
    } else {
        pick(&colors())
    }
}

pub fn bg_chassis() -> Color32 {
    mode(0xe9eef5, |c| c.chassis)
}
pub fn bg_surface() -> Color32 {
    mode(0xffffff, |c| c.surface)
}
pub fn bg_surface_2() -> Color32 {
    mode(0xf1f5f9, |c| c.surface_2)
}
pub fn bg_surface_3() -> Color32 {
    mode(0xe2e8f0, |c| c.surface_3)
}
pub fn bg_inset() -> Color32 {
    mode(0xf8fafc, |c| c.inset)
}
pub fn bg_header() -> Color32 {
    mode(0xf8fafc, |c| c.header)
}
pub fn bg_sidebar() -> Color32 {
    mode(0xf1f5f9, |c| c.sidebar)
}
pub fn bg_window() -> Color32 {
    mode(0xffffff, |c| c.window)
}
/// The top bar in the light mode. ASSUMED: a step darker than the ribbon below it, so the bar
/// reads as its own band; confirmed by the owner looking at it.
pub(crate) const LIGHT_TOP_BAR: u32 = 0xdde5f0;
/// The top bar has its own tone in every style (owner request), each style's `top_bar`.
pub fn bg_top_bar() -> Color32 {
    mode(LIGHT_TOP_BAR, |c| c.top_bar)
}
pub fn bg_ribbon() -> Color32 {
    mode(0xf1f5f9, |c| c.ribbon)
}
pub fn bg_footer() -> Color32 {
    mode(0xf1f5f9, |c| c.footer)
}
pub fn border_subtle() -> Color32 {
    mode(0xcbd5e1, |c| c.border_subtle)
}
pub fn border_strong() -> Color32 {
    mode(0x94a3b8, |c| c.border_strong)
}
pub fn text_primary() -> Color32 {
    mode(0x0f172a, |c| c.text)
}
pub fn text_secondary() -> Color32 {
    mode(0x475569, |c| c.text_2)
}

// The style's value whatever the light mode, for marks that keep it there.
pub fn raw_surface_2() -> Color32 {
    colors().surface_2
}
pub fn raw_surface_3() -> Color32 {
    colors().surface_3
}
pub fn raw_inset() -> Color32 {
    colors().inset
}
pub fn raw_border_subtle() -> Color32 {
    colors().border_subtle
}
pub fn raw_border_strong() -> Color32 {
    colors().border_strong
}
pub fn raw_text() -> Color32 {
    colors().text
}
pub fn raw_text_2() -> Color32 {
    colors().text_2
}
pub fn text_muted() -> Color32 {
    colors().text_muted
}

// Section and status accents.
pub fn accent_organ() -> Color32 {
    colors().organ
}
pub fn accent_piano() -> Color32 {
    colors().piano
}
pub fn accent_synth() -> Color32 {
    colors().synth
}
pub fn accent_fx() -> Color32 {
    colors().fx
}
pub fn accent_morph() -> Color32 {
    colors().morph
}
pub fn accent_warn() -> Color32 {
    colors().warn
}
pub fn accent_gold() -> Color32 {
    colors().gold
}

/// Text and marks on a solid accent fill: dark on the bright accents of a dark style, white on
/// the deep ones of a light style.
pub fn ink() -> Color32 {
    if skin::active().light {
        Color32::WHITE
    } else {
        tokens::INK
    }
}

pub const BG_APP: Color32 = Color32::from_rgb(9, 11, 16);
pub const BG_CHASSIS: Color32 = Color32::from_rgb(16, 19, 26);
pub const BG_SURFACE: Color32 = Color32::from_rgb(22, 26, 36);
pub const BG_SURFACE_2: Color32 = Color32::from_rgb(28, 34, 48);
pub const BG_SURFACE_3: Color32 = Color32::from_rgb(37, 45, 63);
pub const BG_INSET: Color32 = Color32::from_rgb(11, 14, 20);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(35, 42, 58);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(50, 60, 82);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(237, 242, 247);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139);

pub const ACCENT_ORGAN: Color32 = Color32::from_rgb(245, 158, 11);
pub const ACCENT_PIANO: Color32 = Color32::from_rgb(56, 189, 248);
pub const ACCENT_SYNTH: Color32 = Color32::from_rgb(168, 85, 247);
pub const ACCENT_FX: Color32 = Color32::from_rgb(16, 185, 129);
pub const ACCENT_MORPH: Color32 = Color32::from_rgb(34, 211, 238);
pub const ACCENT_WARN: Color32 = Color32::from_rgb(251, 113, 133);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(251, 191, 36);

/// A corner of radius `r` of the shipped look, as the active style rounds it.
pub fn corner(r: u8) -> CornerRadius {
    CornerRadius::same(skin::active().radius(r))
}

/// [`corner`] for a shape whose corners differ: `[nw, ne, sw, se]` of the shipped look.
pub fn corners([nw, ne, sw, se]: [u8; 4]) -> CornerRadius {
    let skin = skin::active();
    CornerRadius {
        nw: skin.radius(nw),
        ne: skin.radius(ne),
        sw: skin.radius(sw),
        se: skin.radius(se),
    }
}

/// Returns a semi-transparent dim tint of an accent color for active pills/buttons.
pub fn dim_accent(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Applies the obsidian/graphite ND Matrix 1 dark pro-VST visuals to an egui context.
pub fn apply_modern_visuals(ctx: &egui::Context) {
    apply_modern_visuals_mode(ctx, false);
}

/// Applies either the Dark Obsidian (`light_mode = false`) or Studio Light (`light_mode = true`)
/// pro-VST theme to an egui context.
pub fn apply_modern_visuals_mode(ctx: &egui::Context, light_mode: bool) {
    LIGHT_MODE_ACTIVE.store(light_mode, Ordering::Relaxed);
    let mut style = Style::default();
    let skin = skin::active();
    let light_mode = light_mode || skin.light;
    let mut visuals = if light_mode {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    let chassis = bg_chassis();
    let surface = bg_surface();
    let surface2 = bg_surface_2();
    let surface3 = bg_surface_3();
    let inset = bg_inset();
    let b_sub = border_subtle();
    let b_str = border_strong();
    let t_pri = text_primary();
    let t_sec = text_secondary();
    let primary = accent_piano();
    let corner = corner(5);

    visuals.dark_mode = !light_mode;
    visuals.override_text_color = Some(t_pri);
    visuals.panel_fill = chassis;
    visuals.window_fill = bg_window();
    visuals.extreme_bg_color = inset;
    visuals.faint_bg_color = surface;
    visuals.window_corner_radius = self::corner(10);
    visuals.window_stroke = Stroke::new(1.0_f32, b_str);
    visuals.menu_corner_radius = self::corner(8);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if light_mode { 45 } else { 200 }),
    };

    visuals.selection.bg_fill = dim_accent(primary, 58);
    visuals.selection.stroke = Stroke::new(1.0_f32, primary);

    visuals.widgets.noninteractive.bg_fill = surface;
    visuals.widgets.noninteractive.weak_bg_fill = inset;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, b_sub);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t_sec);
    visuals.widgets.noninteractive.corner_radius = corner;

    visuals.widgets.inactive.bg_fill = surface2;
    visuals.widgets.inactive.weak_bg_fill = surface2;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, b_sub);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t_pri);
    visuals.widgets.inactive.corner_radius = corner;

    visuals.widgets.hovered.bg_fill = surface3;
    visuals.widgets.hovered.weak_bg_fill = surface3;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, b_str);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t_pri);
    visuals.widgets.hovered.corner_radius = corner;

    visuals.widgets.active.bg_fill = dim_accent(primary, 56);
    visuals.widgets.active.weak_bg_fill = dim_accent(primary, 56);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, t_pri);
    visuals.widgets.active.corner_radius = corner;

    visuals.widgets.open.bg_fill = surface2;
    visuals.widgets.open.weak_bg_fill = surface2;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, primary);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, t_pri);
    visuals.widgets.open.corner_radius = corner;

    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);

    // egui keeps one style per theme and picks by the system's: pin it to what is shown.
    ctx.set_theme(if light_mode {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });

    style.visuals = visuals;
    style.interaction.selectable_labels = false;
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(16.5));
    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = skin.button_padding();
    style.spacing.combo_width = 132.0;
    ctx.set_style(style);
}

/// Generates a crisp `size x size` RGBA ND Matrix 1 gradient rounded-square background
/// (sky -> violet -> amber diagonal gradient, 4x4 supersampled rounded corners).
pub fn m1_gradient_rgba(size: usize) -> Vec<u8> {
    let mut rgba = vec![0u8; size * size * 4];
    let s = size as f32;
    let scale = s / 64.0;
    let radius = 15.0_f32 * scale;
    let margin = 1.5_f32 * scale;
    let inner = s - 2.0 * margin;

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let cx = (fx - s * 0.5).abs() - (inner * 0.5 - radius);
            let cy = (fy - s * 0.5).abs() - (inner * 0.5 - radius);
            let dist = (cx.max(0.0).hypot(cy.max(0.0))) + cx.max(cy).min(0.0) - radius;
            let alpha = (0.5 - dist).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let t = ((fx + fy) / (2.0 * s)).clamp(0.0, 1.0);
            let (r, g, b) = if t < 0.55 {
                let u = t / 0.55;
                (
                    lerp(56.0, 168.0, u),
                    lerp(189.0, 85.0, u),
                    lerp(248.0, 247.0, u),
                )
            } else {
                let u = (t - 0.55) / 0.45;
                (
                    lerp(168.0, 245.0, u),
                    lerp(85.0, 158.0, u),
                    lerp(247.0, 11.0, u),
                )
            };
            let idx = (y * size + x) * 4;
            rgba[idx] = r.round() as u8;
            rgba[idx + 1] = g.round() as u8;
            rgba[idx + 2] = b.round() as u8;
            rgba[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }
    rgba
}

/// Generates a crisp `size x size` RGBA ND Matrix 1 emblem (sky -> violet -> amber diagonal
/// gradient rounded square with 4x4 supersampled anti-aliased obsidian black "M1" emblem),
/// used for the OS window/taskbar icon.
pub fn m1_badge_rgba(size: usize) -> Vec<u8> {
    let mut rgba = m1_gradient_rgba(size);
    let s = size as f32;
    let scale = s / 64.0;
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            if rgba[idx + 3] == 0 {
                continue;
            }
            // 4x4 supersampling for silky smooth anti-aliased glyph edges
            let mut hits = 0.0_f32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let gx = (x as f32 + (sx as f32 + 0.5) * 0.25) / scale;
                    let gy = (y as f32 + (sy as f32 + 0.5) * 0.25) / scale;
                    if is_m1_glyph_pixel_f(gx, gy) {
                        hits += 1.0;
                    }
                }
            }
            let cov = hits / 16.0;
            if cov > 0.0 {
                rgba[idx] = lerp(rgba[idx] as f32, 9.0, cov).round() as u8;
                rgba[idx + 1] = lerp(rgba[idx + 1] as f32, 11.0, cov).round() as u8;
                rgba[idx + 2] = lerp(rgba[idx + 2] as f32, 16.0, cov).round() as u8;
            }
        }
    }
    rgba
}

/// Generates a crisp 64x64 RGBA ND Matrix 1 window icon (sky -> violet -> amber rounded square
/// with obsidian black "M1" emblem).
pub fn m1_window_icon() -> egui::IconData {
    const SIZE: usize = 64;
    egui::IconData {
        rgba: m1_badge_rgba(SIZE),
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Clean HTML-proportioned geometric "M1" strokes in normalized 64x64 coordinates
/// (centered with generous gradient margin matching CSS `.brand-mark` font-size 10px/24px).
fn is_m1_glyph_pixel_f(xf: f32, yf: f32) -> bool {
    if !(21.5..=42.5).contains(&yf) {
        return false;
    }
    // Clean "M" (x: 15.0..38.0, stroke width ~4.2)
    let m_left = (15.0..=19.2).contains(&xf);
    let m_right = (33.8..=38.0).contains(&xf);
    let diag_l = (17.5..=27.2).contains(&xf)
        && yf <= 39.0
        && (yf - (21.5 + (xf - 17.2) * 1.78)).abs() <= 2.25;
    let diag_r = (25.8..=35.5).contains(&xf)
        && yf <= 39.0
        && (yf - (21.5 + (35.8 - xf) * 1.78)).abs() <= 2.25;
    // Clean "1" (x: 42.5..49.0) with angled top flag
    let one_stem = (44.5..=48.8).contains(&xf);
    let one_flag = (41.0..=45.5).contains(&xf)
        && (21.5..=27.5).contains(&yf)
        && (yf - (26.0 - (xf - 41.0) * 0.72)).abs() <= 1.9;
    m_left || m_right || diag_l || diag_r || one_stem || one_flag
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A radius written as a number ignores the style's Rounding setting.
    #[test]
    fn every_corner_of_the_ui_follows_the_style() {
        fn scan(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if !path.ends_with("theme") {
                        scan(&path, found);
                    }
                } else if !path.ends_with("theme.rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (n, line) in text.lines().enumerate() {
                        if line.contains("CornerRadius::same(") || line.contains("CornerRadius {") {
                            found.push(format!("{}:{}", path.display(), n + 1));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        scan(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/modern_ui"),
            &mut found,
        );
        assert!(found.is_empty(), "{found:#?}");
    }

    /// egui rounds windows, menus, popups and tooltips itself, from these two values.
    #[test]
    fn egui_frames_follow_the_style_rounding() {
        let style = *skin::Skin::by_id("graphite").unwrap();
        skin::set_active(style);
        let ctx = egui::Context::default();
        apply_modern_visuals_mode(&ctx, false);
        let visuals = ctx.style().visuals.clone();
        skin::set_active(skin::Skin::CURRENT);
        assert_eq!(
            visuals.window_corner_radius,
            CornerRadius::same(style.radius(10))
        );
        assert_eq!(
            visuals.menu_corner_radius,
            CornerRadius::same(style.radius(8))
        );
    }

    #[test]
    fn corners_of_the_shipped_look_are_kept() {
        let got = corners([10, 8, 4, 0]);
        assert_eq!([got.nw, got.ne, got.sw, got.se], [10, 8, 4, 0]);
    }

    #[test]
    fn icon_is_64x64_with_black_m1_glyph_and_transparent_corners() {
        let icon = m1_window_icon();
        assert_eq!(icon.width, 64);
        assert_eq!(icon.height, 64);
        assert_eq!(icon.rgba.len(), 64 * 64 * 4);
        // Corner (0, 0) is transparent outside rounded rect.
        assert_eq!(icon.rgba[3], 0);
        // A pixel on the "M" left stem (x=17, y=32) is obsidian black (9, 11, 16, 255).
        let idx = (32 * 64 + 17) * 4;
        assert_eq!(&icon.rgba[idx..idx + 4], &[9, 11, 16, 255]);
    }

    #[test]
    fn a_change_of_the_system_theme_does_not_swap_the_styled_slot() {
        let ctx = egui::Context::default();
        apply_modern_visuals_mode(&ctx, false);
        let input = egui::RawInput {
            system_theme: Some(egui::Theme::Light),
            ..Default::default()
        };
        let _ = ctx.run(input, |_| {});
        assert_eq!(ctx.style().visuals.panel_fill, BG_CHASSIS);
    }

    #[test]
    fn dim_accent_preserves_rgb_and_sets_alpha() {
        let c = dim_accent(ACCENT_SYNTH, 40);
        assert_eq!(c.a(), 40);
        assert!(c.r() <= ACCENT_SYNTH.r() && c.b() >= c.r());
    }

    #[test]
    fn apply_modern_visuals_sets_dark_obsidian_panel() {
        let ctx = egui::Context::default();
        apply_modern_visuals(&ctx);
        let style = ctx.style();
        assert!(style.visuals.dark_mode);
        assert_eq!(style.visuals.panel_fill, BG_CHASSIS);
        assert_eq!(style.visuals.extreme_bg_color, BG_INSET);
    }
}
