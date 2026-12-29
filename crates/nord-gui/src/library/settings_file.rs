//! A `.ns4t` (from disk or from the open backup) applied through the menu items, so the menus show
//! the values, the engine or the host gets them as for a user's edit, and they are kept across
//! restarts. Pedal and MIDI settings are not loaded.

use super::BackupLibraryState;
use crate::audio::{AudioCommand, AudioHandle, ProgramEdit, SettingsEdit};
use crate::panel::ui_state::MenuUi;
use nord_core::cbin::{CbinFile, SettingsDecoded};
use nord_panel::menus::Value;
use std::fs::File;
use std::io::BufReader;

/// The Global mode output items, in `SettingsDecoded::global_out` order.
const GLOBAL_OUT: [&str; 7] = [
    "output.3.organ_out",
    "output.3.rotary_out",
    "output.4.piano_a_out",
    "output.4.piano_b_out",
    "output.5.synth_a_out",
    "output.5.synth_b_out",
    "output.5.synth_c_out",
];
/// The bus output items: Main, Sub I, II, III.
const BUS_OUT: [&str; 4] = [
    "output.2.bus_main",
    "output.2.bus_sub1",
    "output.2.bus_sub2",
    "output.2.bus_sub3",
];

/// The menu edits that set what `s` stores.
fn menu_edits(s: &SettingsDecoded) -> Vec<(&'static str, Value)> {
    let index = |v: u8, max: u8| Value::Index(usize::from(v.min(max)));
    let level = |v: i8| Value::Float(f32::from(v.clamp(-6, 6)));
    let mut out = vec![
        (
            "system.2.transpose",
            Value::Int(i32::from(s.transpose.clamp(-6, 6))),
        ),
        (
            "system.3.fine_tune",
            Value::Int(i32::from(s.fine_tune_cents.clamp(-50, 50))),
        ),
        ("sound.2.piano_pedal_noise", level(s.piano_pedal_noise_db)),
        ("sound.3.piano_string_res", level(s.piano_string_res_db)),
        (
            "sound.4.organ_trigger_point",
            index(u8::from(s.organ_trigger_low), 1),
        ),
        ("sound.5.b3_tonewheel_mode", index(s.tonewheel_mode, 2)),
        (
            "sound.6.b3_click_level",
            index(u8::from(s.organ_click_high), 1),
        ),
        ("sound.7.rotary_bass_horn", index(s.rotary_balance, 4)),
        ("sound.8.rotary_rotor_speed", index(s.rotor_speed, 2)),
        ("sound.9.rotary_rotor_acc", index(s.rotor_acc, 2)),
        ("sound.10.rotary_horn_speed", index(s.horn_speed, 2)),
        ("sound.11.rotary_horn_acc", index(s.horn_acc, 2)),
        (
            "output.1.routing_mode",
            index(u8::from(s.per_program_routing), 1),
        ),
    ];
    out.extend(
        BUS_OUT
            .into_iter()
            .zip(s.bus_outputs)
            .map(|(id, v)| (id, index(v, 6))),
    );
    // 7 is the arrow and, for the Rotary, 8 is Auto: the menu's one choice 7.
    out.extend(
        GLOBAL_OUT
            .into_iter()
            .zip(s.global_out)
            .map(|(id, v)| (id, index(v, 7))),
    );
    out
}

/// Sets the menus from `s` and sends each value on; an error when a value could not be sent.
pub(super) fn apply_settings(
    menu: &mut MenuUi,
    audio: &AudioHandle,
    s: &SettingsDecoded,
) -> Result<(), String> {
    let mut lost = 0;
    for (id, value) in menu_edits(s) {
        menu.set(id, value);
        let sent = audio.send_command(AudioCommand::Program(ProgramEdit::Settings(SettingsEdit {
            id,
            value,
        })));
        lost += usize::from(!sent);
    }
    match lost {
        0 => Ok(()),
        n => Err(format!(
            "{n} settings did not reach the engine (queue full); load the file again"
        )),
    }
}

impl BackupLibraryState {
    /// The settings stored in the open backup.
    fn backup_settings(&self) -> Result<SettingsDecoded, String> {
        let archive = self.archive.as_ref().ok_or("Open a sound library first")?;
        let path = self
            .backup_path
            .as_ref()
            .ok_or("Open a sound library first")?;
        let name = archive
            .entries_with_ext(".ns4t")
            .first()
            .map(|e| e.name.clone())
            .ok_or("The backup holds no settings file")?;
        let mut reader = BufReader::new(
            File::open(path).map_err(|e| format!("failed to open '{}': {e}", path.display()))?,
        );
        let bytes = archive
            .read_entry(&mut reader, &name)
            .map_err(|e| e.to_string())?;
        let file = CbinFile::parse(&bytes).map_err(|e| format!("{name}: {e}"))?;
        SettingsDecoded::from_cbin_file(&file).map_err(|e| format!("{name}: {e}"))
    }

    /// Applies the open backup's settings file.
    pub fn import_backup_settings(
        &mut self,
        menu: &mut MenuUi,
        audio: &AudioHandle,
    ) -> Result<String, String> {
        apply_settings(menu, audio, &self.backup_settings()?)?;
        Ok(APPLIED.to_string())
    }
}

/// What the app says after settings were applied.
pub const APPLIED: &str =
    "Loaded system, sound and output settings (pedal and MIDI settings are not loaded)";

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::engine::{GlobalSettings, Stage4Engine};

    fn file() -> SettingsDecoded {
        SettingsDecoded {
            organ_trigger_low: true,
            transpose: -3,
            fine_tune_cents: 12,
            piano_pedal_noise_db: 2,
            piano_string_res_db: -4,
            tonewheel_mode: 2,
            organ_click_high: true,
            rotary_balance: 1,
            horn_speed: 2,
            horn_acc: 0,
            rotor_speed: 0,
            rotor_acc: 2,
            per_program_routing: true,
            bus_outputs: [1, 0, 2, 6],
            global_out: [1, 8, 2, 7, 3, 4, 5],
        }
    }

    /// The menu edits give the engine the state `with_file` gives.
    #[test]
    fn the_edits_reach_the_engine_as_the_file_says() {
        let mut e = Stage4Engine::new(48_000.0);
        for (id, value) in menu_edits(&file()) {
            assert!(SettingsEdit { id, value }.apply(&mut e), "{id}");
        }
        assert_eq!(e.organ_trigger.point, nord_core::engine::TriggerPoint::Low);
        assert_eq!(
            e.global_settings(),
            GlobalSettings::default().with_file(&file())
        );
        assert_eq!(
            e.output_routing,
            nord_core::engine::OutputRouting::default().with_file(&file())
        );
    }

    #[test]
    fn the_settings_entry_of_an_open_backup_is_applied() {
        use crate::library::support::build_synthetic_zip_stored;
        let mut payload = vec![0u8; 76];
        payload[0] = 0x42;
        let file = CbinFile {
            header: nord_core::cbin::CbinHeader {
                format_version: 1,
                kind: nord_core::cbin::CbinKind::Settings,
                bank_index: 0,
                location_index: 0,
                category_id: 0,
                schema_id: 0x6C,
                schema_le: 0x6C,
                checksum: 0,
                reserved: [0; 18],
            },
            payload,
        };
        let zip =
            build_synthetic_zip_stored(&[("Settings/Bank 1/Settings.ns4t", &file.to_bytes())]);
        let path = std::env::temp_dir().join(format!("ns4t-{}.ns4b", std::process::id()));
        std::fs::write(&path, zip).unwrap();
        let (audio, rx) = AudioHandle::new();
        let mut menu = MenuUi::default();
        let mut state = BackupLibraryState::new();
        state.open_backup_path(&path).unwrap();
        assert_eq!(
            state.import_backup_settings(&mut menu, &audio),
            Ok(APPLIED.to_string())
        );
        assert_eq!(rx.try_iter().count(), 24);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_full_queue_is_reported() {
        let (audio, _rx) = AudioHandle::with_capacity(3);
        let mut menu = MenuUi::default();
        let err = apply_settings(&mut menu, &audio, &file()).unwrap_err();
        assert!(err.starts_with("21 settings"), "{err}");
    }

    #[test]
    fn a_backup_must_be_open() {
        let (audio, _rx) = AudioHandle::new();
        let mut menu = MenuUi::default();
        let mut state = BackupLibraryState::new();
        assert!(state.import_backup_settings(&mut menu, &audio).is_err());
    }
}
