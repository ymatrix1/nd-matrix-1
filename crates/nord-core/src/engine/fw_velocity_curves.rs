//! Aux KB "Keyboard Curve" and Extern "Keyboard Velocity" as the ARM applies them
//! (`--firmware-velocity-curves`, opt-in, D1307). Research:
//! `docs/research/system-velocity-curves.md`.
//!
//! VERIFIED (ARM runs of OS v1.66, `tools/arm_velocity_curves.py`): a received note's velocity `v`
//! becomes the internal velocity `r8 = C_k[v]` (`k` = 6 on the global channel; 6, 2, 1 for Aux
//! Soft, Medium, Hard), and an Extern layer transmits `T_j[r8]` (`j` = 1, 2, 3 for Soft, Medium,
//! Hard). EMPIRICAL: section and layer channels use `k` = 6 too (the script sends only global and
//! Aux), and an Aux note on an Extern layer composes both (from the code path; no run sent one).
//! The piano and synth of this engine take a MIDI velocity, not `r8`, so an Aux note reaches them
//! as `T_6[C_k[v]]` (the velocity whose `r8` is nearest), which is exact for Soft and approximate
//! for the others. A piano sound with a level model takes its velocity position from `r8`
//! instead (`fw_touch_positions.rs`), which is exact for all three. The curves are read at setup from the user's own OS update file (D128);
//! nothing of them is stored here.

use super::fw_touch_positions::TouchPositions;
use super::{AuxVelocityCurve, NoteRoute, Stage4Engine};
use crate::dsp_image::{self, cache::ImageCache};
use crate::render_opts_wave::WAVE_TABLES_ENV;
use std::path::Path;
use std::sync::Arc;

/// `bank0_CODE` byte offsets of the 9 curves of 128 `i16` (OS v1.66, v1.68), and of the output
/// tables `T_0..T_6` of 1024 bytes each. VERIFIED: fingerprints below match both images.
/// Checked by `tests::the_os_file_reproduces_the_arm_velocities`.
const CURVE_OFFSETS: [usize; 2] = [0x2B_3140, 0x2B_34A8];
const TABLE_OFFSETS: [usize; 2] = [0x2B_3AB8, 0x2B_3E20];
/// VERIFIED: the block sizes of the listing (`docs/research/system-velocity-curves.md` s2), checked
/// by the fingerprints below over exactly these lengths.
/// Checked by `tests::the_os_file_reproduces_the_arm_velocities`.
const CURVES: usize = 9;
const CURVE_BYTES: usize = CURVES * 256;
const TABLE_LEN: usize = 1024;
const TABLES: usize = 7;
/// FNV-1a 64 of the two blocks (check values, not firmware content). VERIFIED: both OS images give
/// them, `tests::the_os_file_reproduces_the_arm_velocities` under `NS4_WAVE_TABLES`.
const CURVE_FNV: u64 = 0x41bf_0069_b41e_728c;
const TABLE_FNV: u64 = 0x8265_a22c_d811_22d8;

/// Curve index of the global and layer channels.
const GLOBAL: usize = 6;

/// Curve `k` of an Aux KB setting.
fn aux_curve(setting: AuxVelocityCurve) -> usize {
    match setting {
        AuxVelocityCurve::Soft => GLOBAL,
        AuxVelocityCurve::Medium => 2,
        AuxVelocityCurve::Hard => 1,
    }
}

const SETTINGS: [AuxVelocityCurve; 3] = [
    AuxVelocityCurve::Soft,
    AuxVelocityCurve::Medium,
    AuxVelocityCurve::Hard,
];

/// The velocity maps built from the firmware curves, ready for the audio thread.
pub struct VelocityCurves {
    /// Velocity the engine plays for an Aux note, per Aux setting.
    aux: [[u8; 128]; 3],
    /// Extern output velocity, per Extern setting and per source (Aux setting; Soft = global).
    extern_out: [[[u8; 128]; 3]; 3],
    /// Exact piano positions of Aux notes; `None` when the image lacks the touch tables.
    touch: Option<TouchPositions>,
}

// no derive: a debug dump must not print firmware table values
impl std::fmt::Debug for VelocityCurves {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VelocityCurves")
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl VelocityCurves {
    /// `curves[k][v]` is `r8`; `tables[j][r8]` is a MIDI velocity.
    fn build(curves: &[[u16; 128]; CURVES], tables: &[Vec<u8>]) -> Self {
        let through = |k: usize, j: usize| {
            std::array::from_fn(|v| {
                let r8 = usize::from(curves[k][v]).min(TABLE_LEN - 1);
                tables[j][r8].clamp(1, 127)
            })
        };
        Self {
            aux: SETTINGS.map(|s| through(aux_curve(s), GLOBAL)),
            extern_out: [1, 2, 3].map(|j| SETTINGS.map(|s| through(aux_curve(s), j))),
            touch: None,
        }
    }

    /// Reads the curves from an unpacked `bank0_CODE`.
    fn from_code(code: &[u8]) -> Result<Self, String> {
        for (curve_at, table_at) in CURVE_OFFSETS.into_iter().zip(TABLE_OFFSETS) {
            let curve = code.get(curve_at..curve_at + CURVE_BYTES);
            let table = code.get(table_at..table_at + TABLES * TABLE_LEN);
            let (Some(curve), Some(table)) = (curve, table) else {
                continue;
            };
            if fnv1a64(curve) != CURVE_FNV || fnv1a64(table) != TABLE_FNV {
                continue;
            }
            let curves = std::array::from_fn(|k| {
                std::array::from_fn(|v| {
                    let at = 256 * k + 2 * v;
                    u16::from_le_bytes([curve[at], curve[at + 1]])
                })
            });
            let tables: Vec<Vec<u8>> = table.chunks(TABLE_LEN).map(<[u8]>::to_vec).collect();
            let aux = SETTINGS.map(|s| curves[aux_curve(s)]);
            return Ok(Self {
                touch: TouchPositions::from_code(code, &aux, fnv1a64),
                ..Self::build(&curves, &tables)
            });
        }
        Err("velocity curves not found (OS v1.66 and v1.68 are known)".into())
    }

    pub(super) fn from_file(path: &Path) -> Result<Self, String> {
        Self::from_code(&dsp_image::bank0_code(path)?)
    }

    /// Velocity an Aux note plays at under `setting`.
    #[inline]
    fn aux(&self, setting: AuxVelocityCurve, velocity: u8) -> u8 {
        self.aux[setting as usize][usize::from(velocity.min(127))]
    }

    /// Piano velocity positions (per Touch edit value) of an Aux note under `setting`.
    #[inline]
    pub(super) fn touch_positions(
        &self,
        setting: AuxVelocityCurve,
        velocity: u8,
    ) -> Option<[u8; 3]> {
        Some(self.touch.as_ref()?.aux(setting as usize, velocity))
    }

    /// Velocity an Extern layer transmits under `setting` for a note received on `route` while the
    /// Aux KB setting is `aux`.
    #[inline]
    fn extern_out(
        &self,
        setting: AuxVelocityCurve,
        route: NoteRoute,
        aux: AuxVelocityCurve,
        velocity: u8,
    ) -> u8 {
        // The global and layer channels use the curve Aux Soft uses.
        let source = if route == NoteRoute::Aux {
            aux
        } else {
            AuxVelocityCurve::Soft
        };
        self.extern_out[setting as usize][source as usize][usize::from(velocity.min(127))]
    }
}

static CACHE: ImageCache<VelocityCurves> = ImageCache::new();

fn from_env() -> Result<Option<Arc<VelocityCurves>>, String> {
    CACHE.get(
        std::env::var(WAVE_TABLES_ENV).ok().as_deref(),
        VelocityCurves::from_file,
    )
}

/// Whether the curves can be loaded: `Ok(false)` when `NS4_WAVE_TABLES` is unset, `Err` when it
/// names a file that cannot be used.
pub fn velocity_curves_status() -> Result<bool, String> {
    from_env().map(|t| t.is_some())
}

impl Stage4Engine {
    /// Reads the curves once, if an OS update file is named. Setup-time call (reads the file);
    /// installing them changes nothing until [`Self::set_firmware_velocity_curves`].
    pub fn preload_velocity_curves(&mut self) {
        self.velocity_curves_tried = false;
        self.load_velocity_curves_once(|| from_env().ok().flatten());
    }

    /// Runs `load` unless curves are installed or an earlier load already ran.
    fn load_velocity_curves_once(&mut self, load: impl FnOnce() -> Option<Arc<VelocityCurves>>) {
        if self.velocity_curves.is_none() && !self.velocity_curves_tried {
            self.velocity_curves = load();
            self.velocity_curves_tried = true;
        }
    }

    /// Switches the firmware Aux KB and Extern curves. Without an OS update file the engine keeps
    /// its own curves (D22). Reads the file only if no load was tried yet, so a missing file is not
    /// looked for again from the audio thread.
    pub fn set_firmware_velocity_curves(&mut self, on: bool) {
        if on {
            self.load_velocity_curves_once(|| from_env().ok().flatten());
        }
        self.firmware_velocity_curves = on;
    }

    fn active_velocity_curves(&self) -> Option<&VelocityCurves> {
        self.velocity_curves
            .as_deref()
            .filter(|_| self.firmware_velocity_curves)
    }

    /// Velocity a note from the Aux KB channel plays at.
    pub(super) fn aux_velocity(&self, velocity: u8) -> u8 {
        match self.active_velocity_curves() {
            Some(c) => c.aux(self.aux_kb.curve, velocity),
            None => self.aux_kb.curve.map(velocity),
        }
    }

    /// Piano positions of a note on `route` with `velocity` as received: `Some` only for an Aux
    /// note with the switch on and the tables loaded.
    pub(super) fn aux_positions(&self, velocity: u8, route: NoteRoute) -> Option<[u8; 3]> {
        let curves = self.active_velocity_curves()?;
        (route == NoteRoute::Aux).then_some(())?;
        curves.touch_positions(self.aux_kb.curve, velocity)
    }

    /// Velocity Extern layer `i` transmits for a note received on `route` with `velocity` (as
    /// received, before the Aux curve).
    pub(super) fn extern_velocity(&self, i: usize, velocity: u8, route: NoteRoute) -> u8 {
        let setting = self.extern_menu.velocity[i];
        match self.active_velocity_curves() {
            Some(c) => c.extern_out(setting, route, self.aux_kb.curve, velocity),
            None if route == NoteRoute::Aux => setting.map(self.aux_kb.curve.map(velocity)),
            None => setting.map(velocity),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{LayerId, MidiEvent};
    use super::*;

    /// Synthetic curves: `C_k[v] = k * v`, `T_j[r] = r / j` (`T_0` unused).
    fn synthetic() -> VelocityCurves {
        let curves = std::array::from_fn(|k| std::array::from_fn(|v| (k * v) as u16));
        let tables: Vec<Vec<u8>> = (0..TABLES)
            .map(|j| {
                (0..TABLE_LEN)
                    .map(|r| (r / j.max(1)).min(127) as u8)
                    .collect()
            })
            .collect();
        VelocityCurves::build(&curves, &tables)
    }

    #[test]
    fn the_maps_compose_the_source_curve_with_the_output_table() {
        let c = synthetic();
        // Aux plays T_6[C_k[v]]: Soft is the identity, Medium k = 2, Hard k = 1.
        assert_eq!(c.aux(AuxVelocityCurve::Soft, 60), 60);
        assert_eq!(c.aux(AuxVelocityCurve::Medium, 60), 20);
        assert_eq!(c.aux(AuxVelocityCurve::Hard, 60), 10);
        assert_eq!(c.aux(AuxVelocityCurve::Hard, 1), 1, "never a note off");
        // Extern Medium is T_2; a global note reads C_6, an Aux Hard note C_1.
        let (medium, hard) = (AuxVelocityCurve::Medium, AuxVelocityCurve::Hard);
        assert_eq!(c.extern_out(medium, NoteRoute::Global, hard, 30), 90);
        assert_eq!(c.extern_out(medium, NoteRoute::Layer, hard, 30), 90);
        assert_eq!(c.extern_out(medium, NoteRoute::Aux, hard, 30), 15);
    }

    fn sent(e: &mut Stage4Engine, channel: u8) -> u8 {
        e.handle_midi(MidiEvent::NoteOn {
            channel,
            note: 60,
            velocity: 60,
        });
        let out = e.pop_midi_out().expect("a note on");
        assert_eq!(out.status & 0xF0, 0x90);
        out.data2
    }

    #[test]
    fn the_switch_changes_extern_out_only_with_the_curves_loaded() {
        let engine = || {
            let mut e = Stage4Engine::new(48_000.0);
            e.scene.scene_1_mask = 1 << LayerId::SynthA as u8;
            e.extern_out.layers[0].enabled = true;
            e
        };
        let mut plain = engine();
        assert_eq!(sent(&mut plain, 0), 60, "default: engine curves");
        let mut unloaded = engine();
        unloaded.firmware_velocity_curves = true;
        assert_eq!(sent(&mut unloaded, 0), 60, "no tables: engine curves");
        let mut on = engine();
        on.velocity_curves = Some(Arc::new(synthetic()));
        on.firmware_velocity_curves = true;
        // Extern Medium (default) of a global note: T_2[C_6[60]] = 180 clamped to 127.
        assert_eq!(sent(&mut on, 0), 127);
        let mut off = engine();
        off.velocity_curves = Some(Arc::new(synthetic()));
        assert_eq!(sent(&mut off, 0), 60, "loaded but switched off");
    }

    #[test]
    fn only_an_aux_note_gives_the_piano_its_own_position() {
        let mut c = synthetic();
        let aux = SETTINGS.map(|s| std::array::from_fn(|v| (aux_curve(s) * v) as u16));
        let tables: [Vec<u8>; 3] =
            std::array::from_fn(|t| (0..TABLE_LEN).map(|r| (r / 4 + t) as u8).collect());
        c.touch = Some(TouchPositions::build(
            &aux,
            [&tables[0], &tables[1], &tables[2]],
        ));
        let mut e = Stage4Engine::new(48_000.0);
        e.velocity_curves = Some(Arc::new(c));
        e.aux_kb.curve = AuxVelocityCurve::Medium;
        assert_eq!(e.aux_positions(60, NoteRoute::Aux), None, "switched off");
        e.firmware_velocity_curves = true;
        // Medium is curve 2: r8 = 120, position 30 (+1, +2 for the other Touch tables).
        assert_eq!(e.aux_positions(60, NoteRoute::Aux), Some([30, 31, 32]));
        assert_eq!(e.aux_positions(60, NoteRoute::Global), None);
        e.layer_note_on(LayerId::PianoA, 60, 60, NoteRoute::Aux, 1.0);
        assert_eq!(e.piano_a.note_positions(60), Some([30, 31, 32]));
        e.layer_note_on(LayerId::PianoA, 60, 60, NoteRoute::Global, 1.0);
        assert_eq!(e.piano_a.note_positions(60), None);
    }

    #[test]
    fn a_failed_load_is_not_repeated_by_the_switch() {
        let mut e = Stage4Engine::new(48_000.0);
        let mut loads = 0;
        for _ in 0..3 {
            e.load_velocity_curves_once(|| {
                loads += 1;
                None
            });
        }
        assert_eq!(loads, 1);
        assert!(e.velocity_curves_tried);
    }

    #[test]
    fn a_foreign_image_is_rejected() {
        assert!(VelocityCurves::from_code(&vec![0; 0x30_0000]).is_err());
        assert!(VelocityCurves::from_code(&[]).is_err());
    }

    /// The anchor values the ARM runs gave (D1307). Runs only with an OS update file
    /// (`NS4_WAVE_TABLES`, local, never committed).
    #[test]
    fn the_os_file_reproduces_the_arm_velocities() {
        let Ok(path) = std::env::var(WAVE_TABLES_ENV) else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let c = VelocityCurves::from_file(Path::new(path.trim())).unwrap();
        let soft = AuxVelocityCurve::Soft;
        for v in 1..=127 {
            assert_eq!(c.aux(soft, v), v, "Aux Soft is the global response");
        }
        for (setting, want) in [
            (AuxVelocityCurve::Soft, [6, 49, 80, 119, 127]),
            (AuxVelocityCurve::Medium, [4, 31, 64, 106, 127]),
            (AuxVelocityCurve::Hard, [3, 20, 45, 91, 125]),
        ] {
            let got =
                [1, 32, 64, 100, 127].map(|v| c.extern_out(setting, NoteRoute::Global, soft, v));
            assert_eq!(got, want, "{setting:?}");
        }
        // Aux notes: T_6[C_k[v]] with k = 2 (Medium) and 1 (Hard), the curve numbers
        // `tools/arm_velocity_curves.py` matched on 127 of 127 velocities.
        for (setting, want) in [
            (AuxVelocityCurve::Medium, [1, 33, 64, 95, 117]),
            (AuxVelocityCurve::Hard, [1, 17, 50, 83, 108]),
        ] {
            assert_eq!([1, 32, 64, 100, 127].map(|v| c.aux(setting, v)), want);
        }
    }
}
