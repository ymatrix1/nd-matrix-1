//! Knobs, faders, drawbars and the mod wheel for the real ARM0: `PanelEvent::Analog` written as
//! an 8 bit sample into the converter buffer the firmware reads its analog inputs from
//! (`docs/research/panel-analog-inputs.md`). The harness has no converter, so the byte stays
//! until the next write.
//!
//! Ids are offset by [`BASE`] so that the placeholder parameter indices of the plugin bridge
//! never turn a knob by accident.

use nord_arm::machine::Machine;

/// First id of this module. Panel pots are `BASE + 0..43`, the mod wheel is [`WHEEL`].
pub const BASE: u16 = 0x8000;
/// ASSUMED: id of the mod wheel (a choice of this crate).
pub const WHEEL: u16 = BASE + 0x100;
/// ASSUMED: id of the Master Level pot is its firmware logical index 0 plus [`BASE`].
pub const MASTER_LEVEL: u16 = BASE;
/// The sample of channel `n` of group `g` is byte `g * 8 + n`. VERIFIED for group 1, channels 0
/// (Master Level) and 7 (mod wheel) on OS v1.66 (`tests/panel_analog_fw.rs`); ASSUMED for the
/// others, read once from the firmware's reader map with no committed check.
const BUFFER: u32 = 0x8000_F800;
/// ASSUMED beyond the first input: the 43 panel pots fill groups 1 to 7 in order with these
/// counts, read once from the firmware's reader map with no committed check (research note s2).
const POTS_PER_GROUP: [u16; 7] = [6, 8, 2, 6, 6, 7, 8];
/// VERIFIED (`the_panel_wheel_sends_what_midi_cc1_sends`): `(group, channel)` of the mod wheel.
const WHEEL_AT: (u32, u32) = (1, 7);

/// Address of the sample byte of input `id`, `None` for an id that is not mapped.
pub fn address(id: u16) -> Option<u32> {
    if id == WHEEL {
        return Some(BUFFER + WHEEL_AT.0 * 8 + WHEEL_AT.1);
    }
    let mut pot = id.checked_sub(BASE)?;
    for (group, &count) in (1u32..).zip(&POTS_PER_GROUP) {
        if pot < count {
            return Some(BUFFER + group * 8 + u32::from(pot));
        }
        pot -= count;
    }
    None
}

/// Sets input `id` to `value` (full travel `0..=65535`); `false` for an unmapped id.
pub fn set(m: &mut Machine, id: u16, value: u16) -> bool {
    let Some(at) = address(id) else {
        return false;
    };
    let (word, shift) = (at & !3, 8 * (at & 3));
    let old = m.read32(word);
    m.write32(
        word,
        (old & !(0xFF << shift)) | (u32::from(value >> 8) << shift),
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_map_to_the_group_and_channel_of_the_buffer() {
        assert_eq!(address(MASTER_LEVEL), Some(0x8000_F808));
        assert_eq!(address(BASE + 6), Some(0x8000_F810), "second group");
        assert_eq!(address(BASE + 42), Some(0x8000_F83F), "last pot");
        assert_eq!(address(BASE + 43), None);
        assert_eq!(address(WHEEL), Some(0x8000_F80F));
        assert_eq!(address(7), None, "plugin placeholder ids");
    }

    #[test]
    fn set_writes_one_byte_and_keeps_its_neighbours() {
        let mut m = Machine::new();
        m.bus.mem.map(BUFFER, 0x1000);
        m.write32(BUFFER + 8, 0x4433_2211);
        assert!(set(&mut m, BASE + 2, 0xABCD));
        assert_eq!(m.read32(BUFFER + 8), 0x44AB_2211);
        assert!(!set(&mut m, 3, 0xFFFF));
    }
}
