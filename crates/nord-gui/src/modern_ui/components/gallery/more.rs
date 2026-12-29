//! Gallery states of the icon buttons and the containers.

use super::entries::{entry, state, Entry};
use crate::modern_ui::components::*;
use crate::modern_ui::theme::accent_organ;
use egui::Ui;

pub(super) fn icons() -> Vec<Entry> {
    let star = |active| move |ui: &mut Ui| drop(StarButton { active, id: None }.show(ui));
    let gear = |active| move |ui: &mut Ui| drop(GearButton { active, id: None }.show(ui));
    let step = |right| move |ui: &mut Ui| drop(StepButton { right, id: None }.show(ui));
    let theme = |light_mode| {
        move |ui: &mut Ui| {
            drop(
                ThemeButton {
                    light_mode,
                    id: None,
                }
                .show(ui),
            )
        }
    };
    vec![
        entry(
            "star",
            vec![state("off", star(false)), state("on", star(true))],
        ),
        entry(
            "gear",
            vec![state("off", gear(false)), state("on", gear(true))],
        ),
        entry(
            "step",
            vec![state("previous", step(false)), state("next", step(true))],
        ),
        entry(
            "theme",
            vec![state("dark", theme(false)), state("light", theme(true))],
        ),
        entry(
            "remove",
            vec![state("rest", |ui| {
                drop(RemoveButton { label: "Remove x" }.show(ui))
            })],
        ),
        entry(
            "role_tag",
            vec![state("primary", |ui| {
                RoleTag {
                    text: "Primary",
                    accent: accent_organ(),
                }
                .show(ui)
            })],
        ),
        entry(
            "close_undo",
            vec![
                state("close", |ui| drop(CloseButton { id: None }.show(ui))),
                state("undo", |ui| drop(UndoButton { id: None }.show(ui))),
            ],
        ),
    ]
}

pub(super) fn containers() -> Vec<Entry> {
    let row = |count: usize| {
        move |ui: &mut Ui| {
            ui.set_width(200.0);
            SpacedRow {
                count,
                box_width: 30.0,
            }
            .show(ui, |ui| {
                for _ in 0..count {
                    ui.add_sized([30.0, 20.0], egui::Button::new("x"));
                }
            });
        }
    };
    vec![
        entry(
            "section_card",
            vec![state("organ", |ui| {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new("ndm1_bay_row_height"), 120.0_f32));
                ui.set_max_height(150.0);
                let accent = accent_organ();
                SectionCard { accent }.show(ui, |ui| {
                    ui.label("content");
                });
            })],
        ),
        entry(
            "panel",
            vec![state("with text", |ui| {
                Panel.show(ui, |ui| {
                    ui.label("content");
                });
            })],
        ),
        entry(
            "spaced_row",
            vec![state("two", row(2)), state("four", row(4))],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_and_container_has_states() {
        let mut all = icons();
        all.extend(containers());
        assert!(all.iter().all(|e| !e.states.is_empty()));
    }
}
