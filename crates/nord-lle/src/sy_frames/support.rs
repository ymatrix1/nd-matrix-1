//! A core with one hand written voice record.

use nord_sharc::core::Core;

pub fn synthetic_core() -> Core {
    Core::new(&[])
}

/// Voice `v` playing, kernel 2, step `0x100`, gains 2 and 4, frame words +-0.5 and +-0.25.
pub fn poke_voice(core: &mut Core, v: u32, position: u32) {
    let rec = 0x9_2400 + 0x38 * v;
    let mut put = |a: u32, x: u32| core.dm_write(a, x).expect("in SRAM");
    put(rec + 0x08, 2.0f32.to_bits());
    put(rec + 0x09, 4.0f32.to_bits());
    put(rec + 0x14, 0x1C_0851);
    put(rec + 0x2B, position);
    put(rec + 0x2D, 0x100);
    put(rec + 0x33, 0);
    put(rec + 0x3B, 0xE_4C00);
    put(0x9_32CA, 0.5f32.to_bits());
    put(0x9_32CB, (-0.5f32).to_bits());
    put(0x9_32CA + 40, 0.25f32.to_bits() >> 1);
    put(0x9_32CB + 40, (-0.25f32).to_bits() >> 1);
}

#[test]
fn the_record_lands_where_the_tap_reads_it() {
    let mut core = synthetic_core();
    poke_voice(&mut core, 0, 7);
    assert_eq!(core.dm_peek(0x9_2400 + 0x2B), Some(7));
}
