//! Writer for the program switches that the section `pack`s never touch: the layer keyboard
//! zones, the Synth SUSTPED bits, KB Hold / pitch stick and Master Clock Keyboard Sync.
//!
//! `pack` keeps the stored bits, so a program rebuilt from JSON (which carries no stored bytes)
//! lost all of them. Only the importer calls this; engine and GUI write-back keep the stored bits.
//! Spec: `docs/specs/cbin-and-presets.md` (Program write-back). Positions and their provenance are
//! those of the readers ([`super::kb_zone`], [`super::synth_sustain`], [`super::program_perf`]).

use super::bitstream::{BitReader, BitWriter};
use super::container::{CbinError, CbinFile};
use super::presets::{write_deltas, ProgramDecoded};
use super::{
    kb_zone, layer_focus, preset_refs, program_extern, program_perf as perf,
    synth_sustain as sustain,
};

/// Bit position of `Edt_Com_kMasterClockKbdSync` in the payload.
/// VERIFIED: the two value bits, 43..45 half open (body byte 5 bits 4..3). Patching them in a `.ns4p` changes
/// where the v1.66 ARM restarts the pump word (LLE, `tools/lle_pump_clock.py`,
/// `docs/research/pump-clock-boot-pools.md` s2).
const KBD_SYNC_BIT: usize = 43;

/// Writes `width` bits at `at` unless they already decode to `value` under `limit` (a stored
/// value past the list, which the reader clamps, is kept).
pub(super) fn put(
    payload: &mut [u8],
    at: usize,
    width: usize,
    value: u32,
    limit: u32,
) -> Result<(), CbinError> {
    let mut r = BitReader::new(payload);
    r.set_bit_pos(at)?;
    if r.read_bits(width)?.min(limit) == value.min(limit) {
        return Ok(());
    }
    let mut w = BitWriter::new(payload);
    w.set_bit_pos(at)?;
    w.write_bits(value.min(limit), width)
}

type Put = fn(&mut [u8], usize, usize, u32, u32) -> Result<(), CbinError>;

/// [`put`] without the check: always writes.
pub(super) fn put_always(
    payload: &mut [u8],
    at: usize,
    width: usize,
    value: u32,
    limit: u32,
) -> Result<(), CbinError> {
    let mut w = BitWriter::new(payload);
    w.set_bit_pos(at)?;
    w.write_bits(value.min(limit), width)
}

impl ProgramDecoded {
    /// Writes the stored switches of `self` into `file` and refreshes the checksum when a bit
    /// changes.
    pub fn write_stored_switches(&self, file: &mut CbinFile) -> Result<(), CbinError> {
        let mut payload = file.payload.clone();
        self.put_stored_switches(&mut payload, put)?;
        if payload != file.payload {
            file.payload = payload;
            file.refresh_checksum();
        }
        Ok(())
    }

    /// Writes the switches into an 820-byte program payload with `put`: [`put`] leaves a field
    /// that already decodes to the value, [`put_always`] writes it (the encoder, whose writes are
    /// recorded as fields).
    pub(super) fn put_stored_switches(&self, p: &mut [u8], put: Put) -> Result<(), CbinError> {
        let g = &self.global;
        let on = |p: &mut [u8], byte: usize, bit: usize, v: bool| {
            put(p, byte * 8 + bit, 1, u32::from(v), 1)
        };
        put(p, KBD_SYNC_BIT, 2, u32::from(g.master_clock_kbd_sync), 3)?;
        if let Some(refs) = &g.preset_refs {
            for ((bit, width), value) in preset_refs::FIELDS.into_iter().zip(refs.values()) {
                put(p, bit, width, value, u32::MAX >> (32 - width))?;
            }
        }
        for ((section, block, field), code) in kb_zone::FIELDS.into_iter().zip(g.kb_zone) {
            put(p, section * 8 + block + field, 4, u32::from(code), 15)?;
        }
        for (section, (byte, width, bits)) in layer_focus::FIELDS.into_iter().enumerate() {
            for (scene, bit) in bits.into_iter().enumerate() {
                let value = u32::from(g.layer_focus.0[scene][section]);
                put(p, byte * 8 + bit, width, value, (1 << width) - 1)?;
            }
        }
        for (block, flag) in sustain::BLOCKS.into_iter().zip(g.synth_sustain) {
            on(p, sustain::SECTION, block + sustain::SUSTAIN_BIT, flag)?;
        }
        let f = &g.performance;
        on(p, perf::ORGAN, perf::ORGAN_PSTICK_BIT, f.organ_pstick)?;
        for (bit, flag) in perf::PIANO_PSTICK_BITS.into_iter().zip(f.piano_pstick) {
            on(p, perf::PIANO, bit, flag)?;
        }
        on(p, perf::SYNTH, perf::SYNTH_HOLD_COMMON_BIT, f.kb_hold)?;
        for (i, block) in perf::SYNTH_BLOCKS.into_iter().enumerate() {
            on(
                p,
                perf::SYNTH,
                block + perf::BLOCK_PSTICK,
                f.synth_pstick[i],
            )?;
            on(
                p,
                perf::SYNTH,
                block + perf::BLOCK_HOLD,
                f.synth_hold_layer[i],
            )?;
            let range = u32::from(f.synth_range_index[i]);
            put(p, perf::SYNTH * 8 + block + perf::BLOCK_RANGE, 4, range, 9)?;
        }
        if let Some(layers) = &g.extern_layers {
            for (layer, block) in layers.iter().zip(perf::SYNTH_BLOCKS) {
                let at = perf::SYNTH * 8 + block;
                for ((bit, width), value) in program_extern::FIELDS.into_iter().zip(layer.values())
                {
                    put(p, at + bit, width, u32::from(value), (1 << width) - 1)?;
                }
                for (i, bit) in program_extern::CC_VALUE_BITS.into_iter().enumerate() {
                    put(p, at + bit, 7, u32::from(layer.cc_value[i]), 127)?;
                    let mut w = BitWriter::new(p);
                    w.set_bit_pos(at + bit + 7)?;
                    write_deltas(&mut w, layer.cc_value_morph[i], 7, 127)?;
                }
            }
        }
        Ok(())
    }

    /// The `.ns4p` of a program that came from JSON: against `template` when one is given (every
    /// bit the model does not hold is kept), else built from scratch; the stored switches are
    /// written in both cases.
    pub fn import_cbin_file(&self, template: Option<&CbinFile>) -> Result<CbinFile, CbinError> {
        let mut file = match template {
            Some(t) => {
                // A program from JSON holds no stored bytes, so the template side of the
                // comparison must hold none either: only real edits then differ.
                let base = Self::from_cbin_file(t)?;
                let base = Self::from_json(&base.to_json()?)?;
                self.encode_like(t, &base)?
            }
            None => self.to_cbin_file(self.bank_index, self.location_index)?,
        };
        self.write_stored_switches(&mut file)?;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited() -> ProgramDecoded {
        let mut p = ProgramDecoded::default();
        p.global.kb_zone = [0, 6, 4, 9, 1, 2, 3];
        p.global.synth_sustain = [false, true, false];
        p.global.master_clock_kbd_sync = 2;
        p.global.performance.organ_pstick = true;
        p.global.performance.piano_pstick = [false, true];
        p.global.performance.synth_pstick = [true, false, true];
        p.global.performance.synth_range_index = [9, 0, 5];
        p.global.performance.kb_hold = true;
        p.global.performance.synth_hold_layer = [false, true, false];
        p.global.layer_focus.0 = [[1, 0, 2], [0, 1, 1]];
        let mut refs = preset_refs::PresetRefs::default();
        refs.organ.position = 1023;
        refs.synth.name_hash = [u32::MAX, 0, 0x1234_5678];
        refs.synth.layer_count = [3, 0, 1];
        p.global.preset_refs = Some(refs);
        let mut ext = [program_extern::ExternProgram::default(); 3];
        ext[2].enabled = true;
        ext[2].cc_number = [12, 120];
        ext[2].bank_msb = 128;
        ext[2].cc_value = [1, 127];
        ext[2].cc_value_morph[1].ctrl_pedal = -1.0;
        p.global.extern_layers = Some(ext);
        p.global.panel = Some(super::super::program_panel::PanelProgram {
            layer_scene_ii: true,
            aux_kb_curve: 2,
            aux_kb_enabled: true,
            fx_enabled: false,
            pedal_tap: true,
            pedal_layer_scene: true,
        });
        p.global.audio_bus = Some(super::super::audio_routing::ProgramBuses([
            1, 2, 3, 1, 2, 3, 4,
        ]));
        p
    }

    fn back(file: &CbinFile) -> ProgramDecoded {
        ProgramDecoded::from_cbin_file(&CbinFile::parse(&file.to_bytes()).unwrap()).unwrap()
    }

    #[test]
    fn every_switch_survives_json_and_a_fresh_file() {
        let p = edited();
        let from_json = ProgramDecoded::from_json(&p.to_json().unwrap()).unwrap();
        let file = from_json.import_cbin_file(None).unwrap();
        assert!(file.checksum_ok());
        let got = back(&file).global;
        assert_eq!(got.kb_zone, p.global.kb_zone);
        assert_eq!(got.synth_sustain, p.global.synth_sustain);
        assert_eq!(got.master_clock_kbd_sync, 2);
        assert_eq!(got.performance, p.global.performance);
        assert_eq!(got.layer_focus, p.global.layer_focus);
        assert_eq!(got.preset_refs, p.global.preset_refs);
        assert_eq!(got.audio_bus, p.global.audio_bus);
        assert_eq!(got.extern_layers, p.global.extern_layers);
        assert_eq!(got.panel, p.global.panel);
    }

    #[test]
    fn json_without_preset_refs_keeps_the_stored_ones() {
        let template = edited().import_cbin_file(None).unwrap();
        let mut p = back(&template);
        p.global.preset_refs = None;
        p.global.audio_bus = None;
        p.global.extern_layers = None;
        p.global.panel = None;
        let out = p.import_cbin_file(Some(&template)).unwrap();
        assert_eq!(out.to_bytes(), template.to_bytes());
    }

    #[test]
    fn an_unedited_import_against_its_template_is_byte_identical() {
        let mut template = edited().import_cbin_file(None).unwrap();
        // a byte no model field holds, and a range word past the list
        template.payload[31] = 0xAA;
        let at = 327 * 8 + 248 + 67;
        for bit in at..at + 4 {
            template.payload[bit / 8] |= 0x80 >> (bit % 8);
        }
        template.refresh_checksum();
        let json = back(&template).to_json().unwrap();
        let out = ProgramDecoded::from_json(&json)
            .unwrap()
            .import_cbin_file(Some(&template))
            .unwrap();
        assert_eq!(out.to_bytes(), template.to_bytes());
    }

    #[test]
    fn a_switch_edit_reaches_a_templated_import() {
        let template = ProgramDecoded::default().import_cbin_file(None).unwrap();
        let mut p = back(&template);
        p.global.kb_zone[4] = 8;
        let out = p.import_cbin_file(Some(&template)).unwrap();
        assert!(out.checksum_ok());
        assert_eq!(back(&out).global.kb_zone[4], 8);
    }
}
