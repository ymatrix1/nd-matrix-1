//! Piano velocity position of an Aux KB note from the internal velocity `r8`
//! (`--firmware-velocity-curves`, opt-in). Research: `docs/research/system-velocity-curves.md`.
//!
//! VERIFIED (listing and ARM run, `piano-touch-curves.md`): the voice init reads
//! `T = byte[0xC0532664 + (curveId << 10) + r8]`, `curveId` 10, 11, 13 for the three Touch
//! settings. With `r8 = C_k[v]` of the Aux setting this is the exact position; the engine's
//! `T(v)` tables hold it for the global curve only. The tables are read at setup from the
//! user's OS update file (D128); nothing of them is stored here.
//! Checked by `tests::the_os_file_gives_the_engine_tables_on_the_global_curve`.

/// `bank0_CODE` byte offset of the table of `curveId` 0 (OS v1.66, v1.68). VERIFIED: the three
/// fingerprints below match both images.
/// Checked by `tests::the_os_file_gives_the_engine_tables_on_the_global_curve`.
const TABLE_BASE: [usize; 2] = [0x53_2664, 0x53_2A04];
const TABLE_LEN: usize = 1024;
/// `curveId` of Touch edit values 0, 1, 2 (`piano/touch_curve.rs`, VERIFIED there).
/// Checked by `tests::the_os_file_gives_the_engine_tables_on_the_global_curve`.
const CURVE_IDS: [usize; 3] = [10, 11, 13];
/// FNV-1a 64 of the three tables (check values, not firmware content). VERIFIED: both OS images,
/// `tests::the_os_file_gives_the_engine_tables_on_the_global_curve` under `NS4_WAVE_TABLES`.
const TABLE_FNV: [u64; 3] = [
    0x36d3_b5a7_4887_ce28,
    0xa9c4_99a9_6737_203f,
    0x7e04_8184_1c72_896f,
];

/// Positions per Touch edit value, per received velocity, per Aux setting.
pub(super) struct TouchPositions {
    aux: [[[u8; 3]; 128]; 3],
}

impl TouchPositions {
    /// `curves[i][v]` is the `r8` of velocity `v` under Aux setting `i`.
    pub(super) fn build(curves: &[[u16; 128]; 3], tables: [&[u8]; 3]) -> Self {
        let at = |setting: usize, v: usize| {
            let r8 = usize::from(curves[setting][v]).min(TABLE_LEN - 1);
            tables.map(|t| t[r8])
        };
        Self {
            aux: std::array::from_fn(|s| std::array::from_fn(|v| at(s, v))),
        }
    }

    /// `None` when the image does not hold the known tables.
    pub(super) fn from_code(
        code: &[u8],
        curves: &[[u16; 128]; 3],
        fnv: fn(&[u8]) -> u64,
    ) -> Option<Self> {
        TABLE_BASE.into_iter().find_map(|base| {
            let mut tables: [&[u8]; 3] = [&[]; 3];
            for ((table, id), want) in tables.iter_mut().zip(CURVE_IDS).zip(TABLE_FNV) {
                let at = base + id * TABLE_LEN;
                *table = code.get(at..at + TABLE_LEN).filter(|t| fnv(t) == want)?;
            }
            Some(Self::build(curves, tables))
        })
    }

    pub(super) fn aux(&self, setting: usize, velocity: u8) -> [u8; 3] {
        self.aux[setting][usize::from(velocity.min(127))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_is_the_table_byte_at_the_internal_velocity() {
        let curves = std::array::from_fn(|s| std::array::from_fn(|v| ((s + 1) * v) as u16));
        let tables: [Vec<u8>; 3] =
            std::array::from_fn(|t| (0..TABLE_LEN).map(|r| (r + t) as u8).collect());
        let p = TouchPositions::build(&curves, [&tables[0], &tables[1], &tables[2]]);
        assert_eq!(p.aux(0, 10), [10, 11, 12]);
        assert_eq!(p.aux(2, 10), [30, 31, 32]);
        assert_eq!(p.aux(2, 200), p.aux(2, 127), "velocity is clamped");
        assert!(TouchPositions::from_code(&[0; 64], &curves, |_| 0).is_none());
    }

    /// Runs only with an OS update file (`NS4_WAVE_TABLES`, local, never committed): on the
    /// global curve the file's tables give the positions of `piano/touch_curve.rs`.
    #[test]
    fn the_os_file_gives_the_engine_tables_on_the_global_curve() {
        let Ok(path) = std::env::var(crate::render_opts_wave::WAVE_TABLES_ENV) else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let curves = super::super::fw_velocity_curves::VelocityCurves::from_file(path.as_ref())
            .expect("known OS");
        for v in 1..=127u8 {
            let got = curves
                .touch_positions(super::super::AuxVelocityCurve::Soft, v)
                .expect("touch tables");
            let want = [
                crate::piano::touch_curve::TouchCurve::Heavy,
                crate::piano::touch_curve::TouchCurve::Medium,
                crate::piano::touch_curve::TouchCurve::Light,
            ]
            .map(|c| c.velocity_position(v));
            assert_eq!(got, want, "velocity {v}");
        }
    }
}
