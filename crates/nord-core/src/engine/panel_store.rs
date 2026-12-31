//! STORE of the panel switches: Synth SUSTPED, PSTICK and bend range, KB Hold, the GLOBAL effect
//! flags, Aux KB and Extern.
//!
//! Several of these load from a program only under a run switch, so the engine value is not the
//! program's until the user changes it. The engine therefore keeps what the loaded program stores
//! and what the panel showed right after the load. STORE writes the panel value of a setting that
//! changed since, else the loaded program's own value; without a load an unchanged setting keeps
//! the bits of the program stored over.
//!
//! Spec: `docs/specs/cbin-and-presets.md` section 5.7. Control thread only, except
//! [`Stage4Engine::note_panel_load`], which allocates nothing.

use super::program_extern::{bank, cc_number, curve};
use super::*;
use crate::cbin::program_extern::ExternProgram;
use crate::cbin::program_flags::GlobalFxFlags;
use crate::cbin::program_panel::PanelProgram;
use crate::cbin::program_perf::PerformanceFlags;
use crate::cbin::ProgramDecoded;

/// The panel settings as the engine holds them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct PanelValues {
    pub sustain: [bool; 3],
    /// SUSTPED of organ layers A, B.
    pub organ_sustain: [bool; 2],
    /// PSTICK of the seven layers in `LayerId` order.
    pub pstick: [bool; 7],
    pub synth_range: [i8; 3],
    pub kb_hold: [bool; 3],
    pub hold_exclude: [bool; 3],
    pub global: [bool; 3],
    pub aux_enabled: bool,
    pub aux_curve: u8,
    pub extern_layers: [ExternValues; 3],
}

/// The Extern settings of one layer as the engine holds them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct ExternValues {
    enabled: bool,
    velocity: u8,
    devices: [bool; 5],
    cc_number: [u8; 2],
    cc_value: [u8; 2],
    send_on_load: bool,
    bank_lsb: Option<u8>,
    bank_msb: Option<u8>,
    program: u8,
}

impl ExternValues {
    pub(super) fn new(
        layer: &ExternLayer,
        velocity: AuxVelocityCurve,
        devices: ExternDevices,
    ) -> Self {
        Self {
            enabled: layer.enabled,
            velocity: curve_code(velocity),
            devices: [
                devices.mod_wheel,
                devices.aftertouch,
                devices.control_pedal,
                devices.swell_pedal,
                devices.volume_pedal,
            ],
            cc_number: layer.cc_numbers,
            cc_value: layer.cc_values,
            send_on_load: layer.send_on_load,
            bank_lsb: layer.bank_lsb,
            bank_msb: layer.bank_msb,
            program: layer.program,
        }
    }
}

pub(super) fn curve_code(c: AuxVelocityCurve) -> u8 {
    (0..3).find(|&v| curve(v) == c).unwrap_or(1)
}

/// What the loaded program stores for these settings.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Stored {
    sustain: [bool; 3],
    organ_sustain: [bool; 2],
    performance: PerformanceFlags,
    global: GlobalFxFlags,
    extern_layers: Option<[ExternProgram; 3]>,
    panel: Option<PanelProgram>,
}

/// The loaded program's settings and the panel right after the load.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct PanelBaseline {
    stored: Option<Stored>,
    pub shown: PanelValues,
}

/// The value STORE writes: `now` when the panel changed since the load, else the loaded program's
/// value, else what the base program holds.
fn pick<T: PartialEq>(base: T, loaded: Option<T>, shown: T, now: T) -> T {
    if now != shown {
        now
    } else {
        loaded.unwrap_or(base)
    }
}

impl Stage4Engine {
    pub(super) fn panel_values(&self) -> PanelValues {
        let synth = [&self.synth_a, &self.synth_b, &self.synth_c];
        let sharing = self.fx_sharing;
        PanelValues {
            sustain: std::array::from_fn(|i| self.pedals.sustped[4 + i]),
            organ_sustain: std::array::from_fn(|i| self.pedals.sustped[i]),
            pstick: self.pedals.pstick,
            synth_range: std::array::from_fn(|i| self.pedals.pstick_range[4 + i]),
            kb_hold: synth.map(|s| s.perf.kb_hold),
            hold_exclude: synth.map(|s| s.perf.kb_hold_exclude),
            global: [
                sharing.comp_global.is_some(),
                sharing.delay_global.is_some(),
                sharing.reverb_global.is_some(),
            ],
            aux_enabled: self.aux_kb.enabled,
            aux_curve: curve_code(self.aux_kb.curve),
            extern_layers: std::array::from_fn(|i| {
                ExternValues::new(
                    &self.extern_out.layers[i],
                    self.extern_menu.velocity[i],
                    self.extern_menu.devices[i],
                )
            }),
        }
    }

    /// A loaded program starts without GROUP / GLOBAL sharing, unless `program_fx_global` has
    /// just set its stored GLOBAL flags. The reset belongs to the load, so STORE does not read it
    /// as a panel change. Allocation free.
    pub fn clear_program_fx_sharing(&mut self) {
        if !self.program_fx_global {
            self.fx_sharing = FxSharing::default();
            self.panel_baseline.shown.global = [false; 3];
        }
    }

    /// Records a finished program load. Allocation free.
    pub(super) fn note_panel_load(&mut self, prog: &ProgramDecoded) {
        let g = &prog.global;
        self.panel_baseline = PanelBaseline {
            stored: Some(Stored {
                sustain: g.synth_sustain,
                organ_sustain: [prog.organ.sustain_enable_a, prog.organ.sustain_enable_b],
                performance: g.performance,
                global: g.global_fx,
                extern_layers: g.extern_layers,
                panel: g.panel,
            }),
            shown: self.panel_values(),
        };
    }
}

impl PanelBaseline {
    /// Writes the settings of `now` into `prog` (see the module docs).
    pub(super) fn export_into(&self, now: &PanelValues, prog: &mut ProgramDecoded) {
        let (loaded, was) = (self.stored, self.shown);
        let g = &mut prog.global;
        for i in 0..3 {
            g.synth_sustain[i] = pick(
                g.synth_sustain[i],
                loaded.map(|s| s.sustain[i]),
                was.sustain[i],
                now.sustain[i],
            );
        }
        for (i, bit) in [
            &mut prog.organ.sustain_enable_a,
            &mut prog.organ.sustain_enable_b,
        ]
        .into_iter()
        .enumerate()
        {
            *bit = pick(
                *bit,
                loaded.map(|s| s.organ_sustain[i]),
                was.organ_sustain[i],
                now.organ_sustain[i],
            );
        }
        self.export_performance(now, &mut g.performance);
        let flag = |f: GlobalFxFlags| [f.compressor, f.delay, f.reverb];
        let base = flag(g.global_fx);
        let [compressor, delay, reverb] = std::array::from_fn(|i| {
            pick(
                base[i],
                loaded.map(|s| flag(s.global)[i]),
                was.global[i],
                now.global[i],
            )
        });
        g.global_fx = GlobalFxFlags {
            compressor,
            delay,
            reverb,
        };
        if let Some(panel) = g.panel.as_mut() {
            let stored = loaded.and_then(|s| s.panel);
            panel.aux_kb_enabled = pick(
                panel.aux_kb_enabled,
                stored.map(|p| p.aux_kb_enabled),
                was.aux_enabled,
                now.aux_enabled,
            );
            panel.aux_kb_curve = pick(
                panel.aux_kb_curve,
                stored.map(|p| p.aux_kb_curve),
                was.aux_curve,
                now.aux_curve,
            );
        }
        if let Some(layers) = g.extern_layers.as_mut() {
            let stored = loaded.and_then(|s| s.extern_layers);
            for (i, layer) in layers.iter_mut().enumerate() {
                let source = stored.map(|s| s[i]).unwrap_or(*layer);
                *layer = export_extern(source, was.extern_layers[i], now.extern_layers[i]);
            }
        }
    }

    fn export_performance(&self, now: &PanelValues, p: &mut PerformanceFlags) {
        let was = self.shown;
        let loaded = self.stored.map(|s| s.performance);
        let stick =
            |i: usize, base: bool, l: Option<bool>| pick(base, l, was.pstick[i], now.pstick[i]);
        // One stored switch for both organ layers.
        let organ = loaded.map(|l| l.organ_pstick);
        p.organ_pstick = if now.pstick[..2] != was.pstick[..2] {
            now.pstick[0] || now.pstick[1]
        } else {
            organ.unwrap_or(p.organ_pstick)
        };
        for i in 0..2 {
            p.piano_pstick[i] = stick(2 + i, p.piano_pstick[i], loaded.map(|l| l.piano_pstick[i]));
        }
        for i in 0..3 {
            p.synth_pstick[i] = stick(4 + i, p.synth_pstick[i], loaded.map(|l| l.synth_pstick[i]));
            if now.synth_range[i] != was.synth_range[i] {
                if let Some(at) = PSTICK_RANGE_LIST
                    .iter()
                    .position(|&r| r == now.synth_range[i])
                {
                    p.synth_range_index[i] = at as u8;
                }
            } else if let Some(l) = loaded {
                p.synth_range_index[i] = l.synth_range_index[i];
            }
            p.synth_hold_layer[i] = pick(
                p.synth_hold_layer[i],
                loaded.map(|l| l.synth_hold_layer[i]),
                !was.hold_exclude[i],
                !now.hold_exclude[i],
            );
        }
        // One stored switch: the panel sets it on all three Synth layers.
        p.kb_hold = if now.kb_hold != was.kb_hold {
            now.kb_hold.contains(&true)
        } else {
            loaded.map_or(p.kb_hold, |l| l.kb_hold)
        };
    }
}

/// `source` (the program's Extern values) with every setting the panel changed. The CC morph
/// depths, which the engine does not hold, stay.
fn export_extern(source: ExternProgram, was: ExternValues, now: ExternValues) -> ExternProgram {
    let mut out = source;
    if now.enabled != was.enabled {
        out.enabled = now.enabled;
    }
    if now.velocity != was.velocity {
        out.velocity = now.velocity;
    }
    if now.devices != was.devices {
        [
            out.mod_wheel,
            out.aftertouch,
            out.control_pedal,
            out.swell_pedal,
            out.volume_pedal,
        ] = now.devices;
    }
    for i in 0..2 {
        if now.cc_number[i] != was.cc_number[i]
            && cc_number(out.cc_number[i]) != Some(now.cc_number[i])
        {
            out.cc_number[i] = now.cc_number[i] + 1;
        }
        if now.cc_value[i] != was.cc_value[i] {
            out.cc_value[i] = now.cc_value[i];
        }
    }
    if now.send_on_load != was.send_on_load {
        out.send_on_load = now.send_on_load;
    }
    let word = |v: Option<u8>| v.map_or(0, |v| v + 1);
    if now.bank_lsb != was.bank_lsb && bank(out.bank_lsb) != now.bank_lsb {
        out.bank_lsb = word(now.bank_lsb);
    }
    if now.bank_msb != was.bank_msb && bank(out.bank_msb) != now.bank_msb {
        out.bank_msb = word(now.bank_msb);
    }
    if now.program != was.program {
        out.program = now.program;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbin::CbinFile;

    /// A program whose settings differ from the firmware defaults in every group.
    fn program() -> ProgramDecoded {
        let mut p = ProgramDecoded::default();
        let g = &mut p.global;
        g.synth_sustain = [false, true, false];
        g.performance.organ_pstick = true;
        g.performance.piano_pstick = [true, false];
        g.performance.synth_pstick = [false, true, false];
        g.performance.synth_range_index = [7, 1, 3];
        g.performance.kb_hold = true;
        g.performance.synth_hold_layer = [false, true, true];
        g.global_fx.delay = true;
        g.panel.as_mut().unwrap().aux_kb_curve = 2;
        g.extern_layers.as_mut().unwrap()[2].cc_number = [0, 75];
        p
    }

    fn file(p: &ProgramDecoded) -> CbinFile {
        p.import_cbin_file(None).unwrap()
    }

    fn stored(e: &Stage4Engine, base: &CbinFile) -> (CbinFile, ProgramDecoded) {
        let prog = ProgramDecoded::from_cbin_file(base).unwrap();
        let out = e.export_program(&prog).to_cbin_file_like(base).unwrap();
        let back = ProgramDecoded::from_cbin_file(&out).unwrap();
        (out, back)
    }

    #[test]
    fn an_unedited_load_stores_bit_for_bit() {
        for on in [false, true] {
            let template = file(&program());
            let mut e = Stage4Engine::new(48_000.0);
            e.set_program_performance(on);
            e.set_program_fx_global(on);
            e.apply_program(&ProgramDecoded::from_cbin_file(&template).unwrap());
            let (out, _) = stored(&e, &template);
            assert_eq!(out.to_bytes(), template.to_bytes(), "switches {on}");
        }
    }

    #[test]
    fn the_loaded_settings_go_to_another_location() {
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&program());
        let (_, got) = stored(&e, &file(&ProgramDecoded::default()));
        let want = program().global;
        assert_eq!(got.global.synth_sustain, want.synth_sustain);
        assert_eq!(got.global.performance, want.performance);
        assert_eq!(got.global.global_fx, want.global_fx);
        assert_eq!(got.global.panel, want.panel);
        assert_eq!(got.global.extern_layers, want.extern_layers);
    }

    #[test]
    fn each_panel_edit_reaches_the_stored_program() {
        let template = file(&ProgramDecoded::default());
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&ProgramDecoded::default());
        e.pedals.sustped[5] = false;
        e.pedals.pstick[0] = true;
        e.pedals.pstick[3] = true;
        e.set_pstick_range(LayerId::SynthC, -24);
        for synth in [&mut e.synth_a, &mut e.synth_b, &mut e.synth_c] {
            synth.perf.kb_hold = true;
        }
        e.synth_b.perf.kb_hold_exclude = true;
        e.fx_sharing.reverb_global = Some(0);
        e.aux_kb.enabled = true;
        e.aux_kb.curve = AuxVelocityCurve::Hard;
        e.set_layer_extern(0, true);
        e.extern_out.layers[0].cc_numbers = [74, 2];
        e.extern_out.layers[0].bank_msb = Some(3);
        e.extern_out.layers[0].program = 9;
        e.extern_menu.devices[0].aftertouch = false;
        let (out, got) = stored(&e, &template);
        let g = got.global;
        assert_eq!(g.synth_sustain, [true, false, true]);
        assert!(g.performance.organ_pstick && g.performance.kb_hold);
        assert_eq!(g.performance.piano_pstick, [false, true]);
        assert_eq!(g.performance.synth_range_index, [1, 1, 9]);
        assert_eq!(g.performance.synth_hold_layer, [true, false, true]);
        assert!(g.global_fx.reverb && !g.global_fx.delay);
        let panel = g.panel.unwrap();
        assert_eq!((panel.aux_kb_enabled, panel.aux_kb_curve), (true, 2));
        let a = g.extern_layers.unwrap()[0];
        assert_eq!(
            (a.enabled, a.cc_number, a.bank_msb, a.program),
            (true, [75, 3], 4, 9)
        );
        assert!(!a.aftertouch);
        assert!(out.checksum_ok());
    }

    /// Recall, Undo, Redo and Paste reach the audio engine through `swap_state`.
    #[test]
    fn a_swap_of_the_program_keeps_the_baseline() {
        let template = file(&program());
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&ProgramDecoded::from_cbin_file(&template).unwrap());
        let mut state = e.capture_state();
        e.apply_program(&ProgramDecoded::default());
        e.swap_state(&mut state, super::super::handoff::StateMask::ALL);
        assert_eq!(e.pedals.sustped[4..7], [false, true, false]);
        let (out, _) = stored(&e, &template);
        assert_eq!(out.to_bytes(), template.to_bytes());
    }

    #[test]
    fn a_captured_state_keeps_the_baseline() {
        let template = file(&program());
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(&ProgramDecoded::from_cbin_file(&template).unwrap());
        let state = e.capture_state();
        e.apply_program(&ProgramDecoded::default());
        e.apply_state(state);
        let (out, _) = stored(&e, &template);
        assert_eq!(out.to_bytes(), template.to_bytes());
    }

    #[test]
    fn a_store_without_a_load_keeps_the_base_bits() {
        let template = file(&program());
        let e = Stage4Engine::new(48_000.0);
        let (_, got) = stored(&e, &template);
        let want = program().global;
        assert_eq!(got.global.synth_sustain, want.synth_sustain);
        assert_eq!(got.global.performance, want.performance);
        assert_eq!(got.global.global_fx, want.global_fx);
        assert_eq!(got.global.panel, want.panel);
        assert_eq!(got.global.extern_layers, want.extern_layers);
    }

    #[test]
    fn clearing_the_sharing_after_a_load_keeps_the_stored_flags() {
        let template = file(&program());
        let mut e = Stage4Engine::new(48_000.0);
        // Sharing left on from before the load, which the reset then clears.
        e.fx_sharing.delay_global = Some(0);
        e.apply_program(&ProgramDecoded::from_cbin_file(&template).unwrap());
        e.clear_program_fx_sharing();
        let (_, got) = stored(&e, &template);
        assert!(got.global.global_fx.delay);
    }
}
