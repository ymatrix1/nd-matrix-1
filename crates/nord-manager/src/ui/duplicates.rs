//! The "Duplicates" view: repeated sounds in the base backup and in the sound folder, and banks
//! slots holding the same program. It reports only; removing stays with the user.

use super::text::{count, megabytes};
use super::{ManagerApp, View};
use crate::library::{stem, Library};
use crate::plan::{Plan, SlotId};
use crate::slot_label;
use crate::sounds::library_sounds;
use eframe::egui::{self, RichText};
use nord_core::cbin::sound_duplicates::{DuplicateReason, SoundIdentity};
use nord_core::cbin::{duplicate_sets, sound_duplicates, SoundFolder};

/// One duplicate group as text: a headline and the files.
#[derive(Debug, PartialEq, Eq)]
struct Group {
    title: String,
    members: Vec<String>,
}

fn groups(names: &[String], items: &[SoundIdentity]) -> Vec<Group> {
    sound_duplicates(items)
        .into_iter()
        .map(|d| Group {
            title: match d.reason {
                DuplicateReason::SameContent => format!(
                    "Same content: {} more than needed",
                    megabytes(d.extra_bytes)
                ),
                DuplicateReason::SameName => {
                    "Same name, different content: a program cannot tell them apart".into()
                }
            },
            members: d.members.iter().map(|&i| names[i].clone()).collect(),
        })
        .collect()
}

fn base_groups(base: &Library) -> Vec<Group> {
    let entries: Vec<_> = library_sounds(base)
        .map(|(kind, e)| (kind, e, stem(&e.name)))
        .collect();
    let names: Vec<String> = entries.iter().map(|(_, e, _)| e.name.clone()).collect();
    let items: Vec<_> = entries
        .iter()
        .map(|(kind, e, stem)| SoundIdentity {
            kind: *kind,
            stem,
            size: e.uncompressed_size,
            crc32: e.crc32,
        })
        .collect();
    groups(&names, &items)
}

fn folder_groups(folder: &SoundFolder) -> Vec<Group> {
    let names: Vec<String> = folder.sounds.iter().map(|f| f.relative.clone()).collect();
    let items: Vec<_> = folder
        .sounds
        .iter()
        .map(|f| SoundIdentity {
            kind: f.kind,
            stem: f.stem(),
            size: f.size,
            crc32: f.crc32,
        })
        .collect();
    groups(&names, &items)
}

/// Slots (with their names) holding the same program, ignoring the slot itself and the name.
fn program_groups(plan: &Plan, libs: &[Library]) -> Vec<Vec<(SlotId, String)>> {
    let filled: Vec<(SlotId, &str, u32)> = plan
        .slots()
        .filter_map(|(id, s)| {
            let p = libs.get(s.lib)?.program(&s.entry)?;
            Some((id, s.name.as_str(), p.fingerprint))
        })
        .collect();
    duplicate_sets(filled.iter().map(|f| f.2))
        .into_iter()
        .map(|set| {
            set.into_iter()
                .map(|i| (filled[i].0, filled[i].1.to_string()))
                .collect()
        })
        .collect()
}

fn sound_section(ui: &mut egui::Ui, title: &str, groups: &[Group]) {
    ui.heading(title);
    if groups.is_empty() {
        ui.label("No duplicates.");
    }
    for g in groups {
        ui.label(RichText::new(&g.title).strong());
        for m in &g.members {
            ui.label(format!("    {m}"));
        }
    }
    ui.add_space(8.0);
}

impl ManagerApp {
    pub(super) fn duplicates_view(&mut self, ui: &mut egui::Ui) {
        if self.plan.is_none() && self.folder.is_none() {
            ui.label("Open a .ns4b backup or a sound folder to look for duplicates.");
            return;
        }
        let mut show = None;
        if let Some(plan) = &self.plan {
            sound_section(
                ui,
                "Sounds in the backup",
                &base_groups(&self.libs[plan.base]),
            );
        }
        if let Some(folder) = &self.folder {
            sound_section(ui, "Sounds in the sound folder", &folder_groups(folder));
        }
        if let Some(plan) = &self.plan {
            ui.heading("Programs in the banks");
            let sets = program_groups(plan, &self.libs);
            if sets.is_empty() {
                ui.label("No duplicates.");
            }
            for set in sets {
                ui.label(
                    RichText::new(format!(
                        "Same program in {}",
                        count(set.len(), "slot", "slots")
                    ))
                    .strong(),
                );
                for (slot, name) in set {
                    ui.horizontal(|ui| {
                        if ui.button("Show").clicked() {
                            show = Some((slot, name.clone()));
                        }
                        ui.label(format!("{} {name}", slot_label(slot.0, slot.1)));
                    });
                }
            }
        }
        if let Some((slot, name)) = show {
            self.show_slot(slot, name);
        }
    }

    /// Switches to the banks with `slot` selected.
    fn show_slot(&mut self, slot: SlotId, name: String) {
        self.view = View::Banks;
        self.bank = slot.0;
        self.selected = Some(slot);
        self.rename = name;
        self.moving = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::fixtures::{archive, program};

    #[test]
    fn repeated_sounds_and_programs_of_a_backup_are_listed() {
        let p = program(0, 0, None, None);
        let q = program(0, 1, None, None);
        let other = program(0, 2, Some("Grand"), None);
        let lib = Library::from_bytes(
            "b.ns4b",
            archive(&[
                ("Program/Bank A/One.ns4p", &p),
                ("Program/Bank A/Two.ns4p", &q),
                ("Program/Bank A/Three.ns4p", &other),
                ("Piano/Grand/Grand.npno", b"same bytes"),
                ("Piano/Imported/Grand copy.npno", b"same bytes"),
            ]),
        )
        .unwrap();
        let sounds = base_groups(&lib);
        assert_eq!(sounds.len(), 1);
        assert_eq!(
            sounds[0].members,
            ["Piano/Grand/Grand.npno", "Piano/Imported/Grand copy.npno"]
        );
        assert!(sounds[0].title.starts_with("Same content"));
        let libs = vec![lib];
        assert_eq!(
            program_groups(&Plan::new(0, &libs[0]), &libs),
            vec![vec![((0, 0), "One".into()), ((0, 1), "Two".into())]]
        );
    }

    #[test]
    fn folder_name_clashes_are_listed_and_show_goes_to_the_slot() {
        use crate::sounds::fixtures::{folder, sound};
        let (a, b) = (sound("npno", b"a"), sound("npno", b"bb"));
        let (root, f) = folder("dups", &[("x/Grand.npno", &a), ("y/Grand.npno", &b)]);
        let g = folder_groups(&f);
        assert_eq!(g.len(), 1);
        assert!(g[0].title.starts_with("Same name"));
        std::fs::remove_dir_all(root).ok();

        let mut app = ManagerApp::new();
        app.view = View::Duplicates;
        app.show_slot((2, 5), "Pad".into());
        assert_eq!(
            (app.view, app.bank, app.selected),
            (View::Banks, 2, Some((2, 5)))
        );
    }
}
