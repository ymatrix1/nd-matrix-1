//! Settings > Appearance: pick a built-in or saved style, edit one and save it under a name.
//! While a style is edited the whole window previews it; closing Settings drops the draft.

use crate::modern_ui::components::{name_slider, text_field, TrackSlider, ValueBox};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::skin::store;
use crate::modern_ui::theme::skin::user::{self, UserStyle, COLOR_KEYS, NAME_MAX, ROUNDING_RANGE};
use crate::modern_ui::theme::{self, accent_piano, accent_warn, skin};
use crate::modern_ui::widgets::chip_button;
use egui::Ui;

const CAPTION_W: f32 = 84.0;
const SWATCH_LABEL_W: f32 = 72.0;
/// Space between two controls of a row, and between two rows. ASSUMED: layout choice by eye.
const GAP: f32 = 6.0;
/// Space between a colour swatch and its name; the next swatch is farther (`SWATCH_LABEL_W`
/// and `PAIR_GAP`), so a name reads with the swatch before it. ASSUMED: by eye.
const NAME_GAP: f32 = 4.0;
const PAIR_GAP: f32 = 12.0;

/// The Settings pane stacks its columns without spacing, and its cards inherit that.
fn space_out(ui: &mut Ui) {
    ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
    // These cards hold chips, not the push buttons the drawer sizes its rows for.
    ui.spacing_mut().interact_size.y = crate::modern_ui::theme::tokens::CHIP_MIN.y;
}

/// How the Settings drawer draws a titled card.
pub(super) type Card = fn(&mut Ui, &str, &mut dyn FnMut(&mut Ui));

fn caption(ui: &mut Ui, text: &str) {
    ui.add_sized(
        [CAPTION_W, 22.0],
        egui::Label::new(
            egui::RichText::new(text)
                .size(10.0)
                .color(theme::text_secondary()),
        ),
    );
}

/// The id of the style the window shows when no draft is open.
fn chosen(modern: &ModernUiState) -> &str {
    let name = modern
        .ui_style_override
        .as_deref()
        .unwrap_or(&modern.ui_style);
    let known =
        skin::Skin::by_id(name).is_some() || modern.styles.list.iter().any(|s| s.name == name);
    if known {
        name
    } else {
        skin::Skin::CURRENT.id
    }
}

fn pick(modern: &mut ModernUiState, name: &str) {
    modern.ui_style = name.to_string();
    modern.ui_style_override = None;
    modern.styles.draft = None;
    modern.styles.error = None;
}

/// The style to edit: the chosen saved one, or a copy of the chosen built-in one.
fn start_draft(modern: &mut ModernUiState) {
    let name = chosen(modern).to_string();
    let draft = modern
        .styles
        .list
        .iter()
        .find(|s| s.name == name)
        .cloned()
        .unwrap_or_else(|| {
            UserStyle::from_base(skin::Skin::by_id(&name).unwrap_or(&skin::Skin::CURRENT))
        });
    modern.styles.name_input.clone_from(&draft.name);
    modern.styles.draft = Some(draft);
}

/// Saves the draft under the typed name and chooses it.
fn save_draft(modern: &mut ModernUiState) {
    let Some(mut draft) = modern.styles.draft.clone() else {
        return;
    };
    let Some(name) = user::clean_name(&modern.styles.name_input) else {
        modern.styles.error = Some("Type a name that is not a built-in style.".into());
        return;
    };
    draft.name = name.clone();
    let saved = match &modern.styles.path {
        Some(path) => store::save(path, &draft),
        None => Err("there is no settings folder".into()),
    };
    match saved {
        Ok(list) => {
            modern.styles.list = list;
            pick(modern, &name);
        }
        Err(e) => modern.styles.error = Some(format!("Not saved: {e}")),
    }
}

fn delete_style(modern: &mut ModernUiState, name: &str) {
    let Some(path) = &modern.styles.path else {
        return;
    };
    match store::delete(path, name) {
        Ok(list) => {
            modern.styles.list = list;
            pick(modern, skin::Skin::CURRENT.id);
        }
        Err(e) => modern.styles.error = Some(format!("Not deleted: {e}")),
    }
}

/// The page: the style list, then the editor.
pub(super) fn show(ui: &mut Ui, modern: &mut ModernUiState, card: Card) {
    card(ui, "STYLE", &mut |ui| {
        space_out(ui);
        let now = chosen(modern).to_string();
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Built in");
            for s in skin::ALL {
                if chip_button(ui, s.name, now == s.id, accent_piano()).clicked() {
                    picked = Some(s.id.to_string());
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            caption(ui, "Saved");
            if modern.styles.list.is_empty() {
                ui.label(
                    egui::RichText::new("None yet. Customise a style and save it.")
                        .size(10.0)
                        .color(theme::text_muted()),
                );
            }
            for s in &modern.styles.list {
                if chip_button(ui, &s.name, now == s.name, accent_piano()).clicked() {
                    picked = Some(s.name.clone());
                }
            }
        });
        if let Some(name) = picked {
            pick(modern, &name);
        }
    });

    card(ui, "CUSTOMISE", &mut |ui| {
        space_out(ui);
        if modern.styles.draft.is_none() {
            let saved = modern.styles.list.iter().any(|s| s.name == chosen(modern));
            ui.horizontal(|ui| {
                if chip_button(ui, "Customise", false, accent_piano()).clicked() {
                    start_draft(modern);
                }
                if saved && chip_button(ui, "Delete", false, accent_warn()).clicked() {
                    let name = chosen(modern).to_string();
                    delete_style(modern, &name);
                }
            });
        } else {
            editor(ui, modern);
        }
        if let Some(error) = &modern.styles.error {
            ui.label(egui::RichText::new(error).size(10.0).color(accent_warn()));
        }
    });
}

fn editor(ui: &mut Ui, modern: &mut ModernUiState) {
    let mut save = false;
    let mut cancel = false;
    let styles = &mut modern.styles;
    let Some(draft) = &mut styles.draft else {
        return;
    };
    // two rows of fixed cells, so each name sits by its own swatch
    for (row, keys) in COLOR_KEYS.chunks(4).enumerate() {
        ui.horizontal(|ui| {
            caption(ui, if row == 0 { "Colours" } else { "" });
            ui.spacing_mut().item_spacing.x = NAME_GAP;
            for &(key, label) in keys {
                let mut color = draft.color(key);
                if ui.color_edit_button_srgba(&mut color).changed() {
                    draft.colors.insert(key.to_string(), color.to_opaque());
                }
                // left to right, so the name starts at its swatch and the cell keeps its width
                let name_side = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(egui::vec2(SWATCH_LABEL_W, 18.0), name_side, |ui| {
                    ui.set_min_width(SWATCH_LABEL_W);
                    ui.label(egui::RichText::new(label).size(10.0));
                });
                ui.add_space(PAIR_GAP);
            }
        });
    }
    let shown = draft.skin();
    finish_row(ui, "Knobs", user::knob_finishes(), shown.knob, |v| {
        draft.knob = Some(v)
    });
    finish_row(ui, "Lights", user::led_finishes(), shown.led, |v| {
        draft.led = Some(v)
    });
    finish_row(ui, "Panels", user::card_finishes(), shown.card, |v| {
        draft.card = Some(v)
    });
    ui.horizontal(|ui| {
        caption(ui, "Rounding");
        let mut r = shown.radius_scale;
        let (min, max) = ROUNDING_RANGE;
        // the box before the rail, as on the UI scale row; it shows the value of the last frame
        let text = format!("{r:.2}");
        ValueBox {
            text: &text,
            staged: false,
        }
        .show(ui);
        let slider = TrackSlider::allocate(ui);
        name_slider(ui, &slider.response, "Rounding", r);
        let pressed = slider.response.clicked() || slider.response.dragged();
        if let Some(pos) = slider.response.interact_pointer_pos().filter(|_| pressed) {
            r = min + slider.fraction(pos.x) * (max - min);
            draft.rounding = Some(r);
        }
        slider.paint(ui, (r - min) / (max - min));
    });
    ui.horizontal(|ui| {
        caption(ui, "Labels");
        for (label, mono) in [("Plain", false), ("Monospace", true)] {
            if chip_button(ui, label, shown.mono_labels == mono, accent_piano()).clicked() {
                draft.mono_labels = Some(mono);
            }
        }
    });
    ui.horizontal(|ui| {
        caption(ui, "Name");
        ui.add(text_field(
            egui::TextEdit::singleline(&mut styles.name_input)
                .char_limit(NAME_MAX)
                .desired_width(180.0),
        ));
        save = chip_button(ui, "Save", false, accent_piano()).clicked();
        cancel = chip_button(ui, "Cancel", false, accent_piano()).clicked();
    });
    if save {
        save_draft(modern);
    }
    if cancel {
        modern.styles.draft = None;
        modern.styles.error = None;
    }
}

/// A file name of a finish as a chip label: `accent-bar` reads `Accent bar`.
fn title(name: &str) -> String {
    let mut chars = name.replace('-', " ").chars().collect::<Vec<_>>();
    if let Some(first) = chars.first_mut() {
        first.make_ascii_uppercase();
    }
    chars.into_iter().collect()
}

fn finish_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    label: &str,
    options: &[(&str, T)],
    now: T,
    mut set: impl FnMut(T),
) {
    ui.horizontal_wrapped(|ui| {
        caption(ui, label);
        for (name, value) in options {
            if chip_button(ui, &title(name), *value == now, accent_piano()).clicked() {
                set(*value);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_file(name: &str) -> ModernUiState {
        let dir = std::env::temp_dir().join(format!("ndm1-appear-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let mut m = ModernUiState::new(true);
        m.styles.load(&dir.join("modern_ui.json"));
        m
    }

    #[test]
    fn finish_names_read_as_labels() {
        assert_eq!(title("accent-bar"), "Accent bar");
        assert_eq!(title("arc"), "Arc");
    }

    #[test]
    fn a_draft_is_saved_chosen_and_deleted() {
        let mut m = with_file("save");
        m.ui_style = "midnight".into();
        start_draft(&mut m);
        assert_eq!(m.styles.draft.as_ref().unwrap().base, "midnight");
        m.styles.name_input = "Walnut".into();
        save_draft(&mut m);
        assert!(m.styles.error.is_some() && m.styles.list.is_empty());
        m.styles.name_input = " Gig ".into();
        save_draft(&mut m);
        assert_eq!(chosen(&m), "Gig");
        assert!(m.styles.draft.is_none() && m.styles.error.is_none());
        delete_style(&mut m, "Gig");
        assert_eq!(chosen(&m), "current");
        assert!(m.styles.list.is_empty());
    }

    #[test]
    fn a_missing_choice_shows_as_the_shipped_look_and_a_pick_ends_the_flag() {
        let mut m = ModernUiState::new(true);
        m.ui_style = "deleted elsewhere".into();
        assert_eq!(chosen(&m), "current");
        m.ui_style_override = Some("walnut".into());
        assert_eq!(chosen(&m), "walnut");
        pick(&mut m, "graphite");
        assert_eq!(chosen(&m), "graphite");
    }

    #[test]
    fn the_page_draws_with_and_without_a_draft() {
        fn card(ui: &mut Ui, title: &str, body: &mut dyn FnMut(&mut Ui)) {
            ui.label(title);
            body(ui);
        }
        let mut m = ModernUiState::new(true);
        for draft in [false, true] {
            if draft {
                start_draft(&mut m);
            }
            let ctx = egui::Context::default();
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| show(ui, &mut m, card));
            });
            assert!(!out.shapes.is_empty());
        }
    }
}
