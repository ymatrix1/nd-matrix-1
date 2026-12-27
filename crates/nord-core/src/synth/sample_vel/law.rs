//! Table position of one key and velocity: the ARM table builder and the DSP note-on in one step.

/// Keys of the three curve points. VERIFIED: `tools/sty_env_table.py`.
const POINTS: [i32; 3] = [40, 64, 88];
/// Positions run `-64..=64`: the index of the fully open end.
pub(super) const OPEN: i32 = 64;
/// VERIFIED: the DSP reads the 129 entry table four entries above the sounding key (24 of 24 runs
/// at keys 36, 60, 84 and 96), checked by `tools/sample_vel_lle.py` (`census`).
const INDEX_OFFSET: i32 = 4;

/// The velocity floor of the table entry of `note`: `point - 64` on the lines through the keys
/// 40, 64 and 88, rounded down and extrapolated, the offset from the middle point saturated to a
/// byte, the result read as a signed byte.
///
/// VERIFIED: the ARM routine `0xC01BBE4C` builds this byte (`tools/sty_env_table.py`).
pub(super) fn floor_at(points: [u8; 3], note: i32) -> i32 {
    let v = points.map(|p| i32::from(p) - 64);
    let key = (note + INDEX_OFFSET).clamp(0, 128);
    let (a, b) = if key < POINTS[1] { (0, 1) } else { (1, 2) };
    let span = POINTS[b] - POINTS[a];
    let curve = v[a] + ((v[b] - v[a]) * (key - POINTS[a])).div_euclid(span);
    let top = v[1] + (curve - v[1]).clamp(-128, 127);
    i32::from(top as i8)
}

/// `x + (64 - x) w` rounded down and clipped to `-64..=64`, `w` in Q1.31.
///
/// VERIFIED: the DSP note-on (PNO core 2 `0x1204bc..`) gives these positions, test
/// `the_positions_equal_the_running_dsp`.
pub(super) fn position(floor: i32, weight: u32) -> i32 {
    let move_up = (i64::from(OPEN - floor) * i64::from(weight)) >> 31;
    (floor + move_up as i32).clamp(-OPEN, OPEN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::key_velocity::key_velocity_g;
    use crate::synth::sample_eq::velocity_weight;

    /// `(points, [key, velocity, position])` read from the running DSP (`lle_engine_run`
    /// `--sample-sty`, coefficient word looked up in the table): three factory samples.
    #[test]
    fn the_positions_equal_the_running_dsp() {
        let runs = [
            ([50, 62, 86], [-7, 27, 25, 56]),
            ([50, 74, 86], [-7, 34, 25, 55]),
            ([74, 86, 102], [15, 41, 40, 59]),
        ];
        for (points, want) in runs {
            let got = [(36, 40), (60, 80), (84, 40), (96, 100)].map(|(key, vel)| {
                let w = velocity_weight(key_velocity_g(vel), false);
                position(floor_at(points, key), w)
            });
            assert_eq!(got, want, "{points:?}");
        }
    }

    #[test]
    fn the_floor_is_extrapolated_and_wraps_as_a_byte() {
        assert_eq!(floor_at([50, 74, 86], 36), -14);
        assert_eq!(floor_at([127; 3], 0), 63);
        // 10 + the saturated 127 is past the byte
        assert_eq!(floor_at([0, 74, 127], 124), -119);
        assert_eq!(position(63, velocity_weight(127, false)), 63);
        assert_eq!(position(-100, 0), -64);
    }
}
