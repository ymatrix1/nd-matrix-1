//! AccessKit names and the stable control ids of painted widgets.

use egui::{Id, Response, Ui};
use std::collections::HashMap;

/// Tells AccessKit (screen readers, the UI walkthrough test) what a painted control is.
/// `selected` is the state of an on/off control.
pub fn name_button(ui: &Ui, resp: &Response, label: &str, selected: Option<bool>) {
    let (on, kind) = (ui.is_enabled(), egui::WidgetType::Button);
    resp.widget_info(|| match selected {
        Some(s) => egui::WidgetInfo::selected(kind, on, s, label),
        None => egui::WidgetInfo::labeled(kind, on, label),
    });
}

/// [`name_button`] for a painted knob, fader or drawbar.
pub fn name_slider(ui: &Ui, resp: &Response, label: &str, value: f32) {
    let on = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::slider(on, f64::from(value), label));
}

fn registry() -> Id {
    Id::new("ndm1_control_ids")
}

/// The kind of a control whose height differs from a plain button's (`theme::tokens`). The
/// geometry rules (`tests/ux_consistency.rs`) read it; every other button is a plain button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// A toggle or radio pill ([`super::Chip`]), and the arp step cells.
    Chip,
    /// A button inside a framed group or a layer strip: the layout and scale switches, the
    /// scene and layer letters, the octave steps.
    Segment,
    /// The smallest layer strip toggles: keyboard zones and pedal flags.
    Mini,
    /// A row of the Settings sidebar.
    NavRow,
    /// The painted ON/OFF pill.
    Switch,
    /// An octave arrow beside the keybed: as tall as the keys, so no fixed height.
    KeySide,
}

fn classes_id() -> Id {
    Id::new("ndm1_control_classes")
}

/// Records the [`Class`] of the widget of `resp`.
pub fn classify(ui: &Ui, resp: &Response, class: Class) {
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<HashMap<Id, Class>>(classes_id())
            .insert(resp.id, class);
    });
}

/// Every classified widget seen so far.
pub fn classes(ctx: &egui::Context) -> HashMap<Id, Class> {
    ctx.data(|d| d.get_temp(classes_id()).unwrap_or_default())
}

/// Records that the widget of `resp` is the control `id` (a nord-panel inventory id), so that one
/// handler (a right-click menu, a test) can find the control under a `Response`. `None` records
/// nothing. Every component calls this with its `id` prop.
pub fn tag(ui: &Ui, resp: &Response, id: Option<&'static str>) {
    let Some(id) = id else { return };
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<HashMap<Id, &'static str>>(registry())
            .insert(resp.id, id);
    });
}

/// The control id recorded by [`tag`] for the widget `widget`.
pub fn tag_of(ctx: &egui::Context, widget: Id) -> Option<&'static str> {
    ctx.data(|d| {
        d.get_temp::<HashMap<Id, &'static str>>(registry())
            .and_then(|m| m.get(&widget).copied())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tagged_response_is_found_by_its_widget_id() {
        let ctx = egui::Context::default();
        let mut ids = Vec::new();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let tagged = ui.button("a");
                let plain = ui.button("b");
                tag(ui, &tagged, Some("organ.drive"));
                tag(ui, &plain, None);
                ids = vec![tagged.id, plain.id];
            });
        });
        assert_eq!(tag_of(&ctx, ids[0]), Some("organ.drive"));
        assert_eq!(tag_of(&ctx, ids[1]), None);
    }

    #[test]
    fn a_classified_response_keeps_its_class() {
        let ctx = egui::Context::default();
        let mut id = None;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let tab = ui.button("t");
                classify(ui, &tab, Class::NavRow);
                id = Some(tab.id);
            });
        });
        assert_eq!(classes(&ctx).get(&id.unwrap()), Some(&Class::NavRow));
    }

    #[test]
    fn a_component_records_its_id_prop() {
        let ctx = egui::Context::default();
        let mut id = None;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let chip = crate::modern_ui::components::Chip {
                    label: "B3",
                    active: false,
                    accent: egui::Color32::WHITE,
                    id: Some("organ.model"),
                };
                id = Some(chip.show(ui).response.id);
            });
        });
        assert_eq!(id.and_then(|i| tag_of(&ctx, i)), Some("organ.model"));
    }
}
