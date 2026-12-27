//! Host-side values of `nord-lle` and the FX objects they name, compared with what the firmware
//! itself does or holds: the pool-count read sites, the DSP channel table and the recorded boot
//! messages, the FX unit and pump objects, the `sty` routines.
//!
//! Needs local, never committed images (D20, D128): `NS4_LLE_DIR` with
//! `arm/{bank0_CODE.bin,bank0_SRAM.bin,eeprom-blank.bin}` of OS v1.66, and for some tests
//! `boot_log.jsonl`, `arm/eeprom-sample.bin` and `arm/sample.nsmp4`. No other images give these
//! values; build them with:
//!
//! ```text
//! python tools/make_program_eeprom.py - - "$NS4_LLE_DIR/arm/eeprom-blank.bin"
//! python tools/make_program_eeprom.py - "Acoustic Guitar.ns4p" "$NS4_LLE_DIR/arm/eeprom-sample.bin"
//! ```
//!
//! The program is `Program/Bank A/Acoustic Guitar.ns4p` and `arm/sample.nsmp4` is
//! `Samp Lib/Accordion_Harm/Carina Accordion 1_PS 4.1.nsmp4`, both of the v1.66 factory bank.
//! Without the variable every test prints `SKIPPED`; with it, a missing file fails.

mod fw_values_common;

use fw_values_common::{boot, read};
use nord_lle::arm::Arm0;
use nord_lle::fx_install_at::{
    apply_unit_types, fill_pools, find_pump_lists, pumps, PUMP_FN, PUMP_LISTS, PUMP_VTABLE,
    SLOT_BASE, UNIT_VTABLE,
};
use nord_lle::{boot_pools, return_feed, sample_sty};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn the_pool_count_and_reverb_length_sites_call_the_spi_word_read() {
    let Some(mut a) = boot() else { return };
    let m = &mut a.machine;
    let read = m.dsp_word_read_address().expect("known OS");
    let sites = boot_pools::REVERB_LEN_READ_SITES
        .iter()
        .chain([&boot_pools::READ_SITE]);
    for &site in sites {
        let word = m.read32(site);
        assert_eq!(word >> 24, 0xEB, "{site:#x} is not a `bl`");
        let offset = ((word << 8) as i32 >> 6) as u32;
        assert_eq!(site.wrapping_add(8).wrapping_add(offset), read, "{site:#x}");
    }
    assert!(boot_pools::install(m, Default::default()), "v1.66 layout");
}

#[test]
fn the_routines_the_host_calls_or_hooks_are_function_entries() {
    let Some(mut a) = boot() else { return };
    let m = &mut a.machine;
    let flush = nord_lle::display::flush_address(m).expect("known OS");
    for at in [PUMP_FN, nord_lle::fx_install_at::UNIT_COMMIT, flush] {
        // `push {.., lr}` (`stmdb sp!`): an address one word off is not an entry
        let word = m.read32(at);
        assert_eq!(word >> 16, 0xE92D, "{at:#x}: {word:#x}");
        assert_ne!(word & 1 << 14, 0, "{at:#x} does not save lr");
    }
}

#[test]
fn the_channel_table_names_the_master_clock_words() {
    let Some(mut a) = boot() else { return };
    let m = &mut a.machine;
    for (k, &word) in return_feed::MASTER_CLOCK_WORDS.iter().enumerate() {
        // record: {path 2, byte address, 0x10, 0}
        let at = m.read32(0xC054_9DE8 + 16 * k as u32 + 4);
        assert_eq!(at, 0x2800_0000 + 4 * word, "record {k}");
    }
}

#[test]
fn the_boot_messages_carry_the_tempo_word_to_pno_core_1() {
    let Some(log) = read("boot_log.jsonl") else {
        return;
    };
    let log = String::from_utf8(log).expect("utf-8 boot log");
    let want = nord_lle::golden::tempo::message(120.0);
    let found = nord_lle::load::parse_boot_log(&log)
        .into_iter()
        .filter(|m| m.word1 == want.word1 && m.comm == want.comm)
        .collect::<Vec<_>>();
    assert_eq!(found.len(), 1, "one tempo write");
    assert_eq!((found[0].pc, found[0].word2), (want.pc, want.word2));
    // the address map: the tempo word of PNO core 1 and the master level word of FX core 1
    use nord_lle::route::resolve;
    assert_eq!(resolve(want.word1), (1, 0xB_016E));
    assert_eq!(resolve(0x282D_9460), (1, 0xB_6518));
    assert_eq!(want.comm as u32, return_feed::PNO_COMM);
}

#[test]
fn the_sty_sender_routines_are_the_group_objects_of_the_parameter_block() {
    // block slot of the first object of each group (`tools/sty_send_map.py`)
    const SLOTS: [u32; 8] = [0x44, 0x58, 0x6C, 0x80, 0xF4, 0x140, 0x17C, 0x1D8];
    let Some(mut a) = boot() else { return };
    let m = &mut a.machine;
    let layer = m.read32(nord_lle::sample_bind::LAYER_TABLE);
    for (slot, sender) in SLOTS.into_iter().zip(sample_sty::SENDERS) {
        let object = m.read32(layer + sample_sty::BLOCK + slot);
        assert_eq!(m.read32(object + 4), sender, "slot {slot:#x}");
    }
}

#[test]
fn the_pump_lists_and_the_fx_units_are_where_the_host_looks() {
    let Some(mut a) = boot() else { return };
    let m = &mut a.machine;
    let mut pumps = 0;
    for list in PUMP_LISTS {
        for k in 0..=m.read32(list) {
            let pump = m.read32(list + 4 + 4 * k);
            if pump != 0 && m.read32(pump) == PUMP_VTABLE {
                pumps += 1;
            }
        }
    }
    assert_eq!(pumps, 14);
    let mut before = BTreeMap::new();
    for at in (0x9100_0000u32..0x9140_0000).step_by(4) {
        if m.read32(at) == UNIT_VTABLE {
            before.insert(m.read32(at + 4), m.read32(at + 8));
        }
    }
    assert_eq!(
        before.keys().copied().collect::<Vec<_>>(),
        (0..12).collect::<Vec<_>>()
    );
    // the edit path's unit class: twelve objects, index word 0..=11
    let mut edit_units = BTreeSet::new();
    for at in (0x9100_0000u32..0x9140_0000).step_by(4) {
        if m.read32(at) == nord_lle::fx_unit_edit::UNIT_VTABLE {
            edit_units.insert(m.read32(at + nord_lle::fx_unit_edit::UNIT_INDEX));
        }
    }
    assert_eq!(edit_units, (0..12).collect());
    m.bus.capture_real_ports();
    for (unit, core2) in [(0u32, false), (5, true)] {
        // types 0..=5 post a whole amp stage, 6..=9 only a few words
        for (t, whole) in [
            (1u32, true),
            (9, false),
            (3, true),
            (6, false),
            (4, true),
            (0, true),
            (2, true),
            (7, false),
            (5, true),
            (8, false),
        ] {
            m.bus.messages.clear();
            assert_eq!(apply_unit_types(m, |i| (i == unit).then_some(t)), 1);
            let posts: Vec<_> = m.bus.messages.iter().filter(|x| x.comm == 0).collect();
            if whole {
                assert_eq!(posts.len(), 34, "unit {unit} type {t}");
            } else {
                assert!((1..34).contains(&posts.len()), "unit {unit} type {t}");
            }
            assert!(posts.iter().all(|x| (x.word1 & 0x0080_0000 != 0) == core2));
        }
    }
}

/// The words of the stage record windows that the firmware's pumps post, run over the slot pools
/// the host fills (the steps of `FxInstallAt`), per chip and core.
#[test]
fn the_pumps_post_the_stage_rows_of_the_kinds_the_host_hands_out() {
    let Some(mut a) = boot() else { return };
    let m = &mut a.machine;
    apply_unit_types(m, |i| match i {
        0..=4 => Some(3),
        5..=9 => Some(4),
        _ => None,
    });
    let edit = |id, value| nord_lle::fx_unit_edit::Edit { id, value };
    let edits = [edit(0x1BA, 3), edit(0x1B8, 1)];
    assert!(nord_lle::fx_unit_edit::apply_to(m, &edits, None) > 0);
    let lists = find_pump_lists(m);
    let pno = lists.iter().copied().min().expect("lists");
    let (mut next, mut filled) = (SLOT_BASE, [0; 3]);
    m.bus.capture_real_ports();
    m.bus.messages.clear();
    for _ in 0..4 {
        fill_pools(m, &lists, pno, &mut next, &mut filled);
        for pump in pumps(m, &lists) {
            m.call_preserving(PUMP_FN, &[pump, 1], 20_000_000);
        }
    }
    let words = |comm: u8, core2: u32, window: std::ops::Range<u32>| -> Vec<u32> {
        let set: BTreeSet<u32> = m
            .bus
            .messages
            .iter()
            .filter(|x| x.comm == comm && x.word1 & 0x0080_0000 == core2)
            .map(|x| x.word1.wrapping_sub(0x2800_0000 + core2) / 4)
            .filter(|w| window.contains(w))
            .collect();
        set.into_iter().collect()
    };
    let fx = 0xB_63E0..0xB_6520;
    let got = [
        words(0, 0, fx.clone()),
        words(0, 0x0080_0000, fx),
        words(1, 0, 0xC_2F00..0xC_3040),
    ];
    // which stage (pointer and coefficient words) each row got: an FNV-1a of the ordered posts
    let order = m
        .bus
        .messages
        .iter()
        .filter(|x| x.comm < 2)
        .flat_map(|x| [u32::from(x.comm), x.word1, x.word2])
        .fold(0xCBF2_9CE4_8422_2325u64, |h, w| {
            (h ^ u64::from(w)).wrapping_mul(0x0100_0000_01B3)
        });
    // captured from this run; row `k` of a core starts at `0xB63EE + 8 k + 2 (k / 5)`
    assert_eq!(got[0], FX1_WORDS);
    assert_eq!(got[1], FX2_WORDS);
    assert_eq!(got[2], PNO_WORDS);
    assert_eq!(order, PUMP_POSTS, "{order:#x}");
}

const FX1_WORDS: [u32; 45] = [
    0xB63EC, 0xB63EE, 0xB63EF, 0xB63F0, 0xB63F1, 0xB63F2, 0xB6416, 0xB6418, 0xB6419, 0xB641A,
    0xB641B, 0xB641C, 0xB6428, 0xB6442, 0xB6443, 0xB6444, 0xB6445, 0xB6446, 0xB6452, 0xB6464,
    0xB646E, 0xB646F, 0xB6470, 0xB6471, 0xB6472, 0xB648E, 0xB6498, 0xB6499, 0xB649A, 0xB649B,
    0xB649C, 0xB64A0, 0xB64C2, 0xB64C3, 0xB64C4, 0xB64C5, 0xB64C6, 0xB64CA, 0xB64DC, 0xB64EE,
    0xB64EF, 0xB64F0, 0xB64F1, 0xB64F2, 0xB6506,
];
const FX2_WORDS: [u32; 10] = [
    0xB63EC, 0xB6416, 0xB6428, 0xB6452, 0xB6464, 0xB648E, 0xB64A0, 0xB64CA, 0xB64DC, 0xB6506,
];
const PUMP_POSTS: u64 = 0x1156_7279_1401_C555;
const PNO_WORDS: [u32; 23] = [
    0xC2F48, 0xC2F4A, 0xC2F4B, 0xC2F4C, 0xC2F4D, 0xC2F4E, 0xC2F52, 0xC2F53, 0xC2F54, 0xC2F55,
    0xC2F56, 0xC2F82, 0xC2F9C, 0xC2F9D, 0xC2F9E, 0xC2F9F, 0xC2FA0, 0xC2FBC, 0xC2FC6, 0xC2FC7,
    0xC2FC8, 0xC2FC9, 0xC2FCA,
];

#[test]
fn every_boot_message_to_the_tone_and_fx_chips_lands_in_a_window() {
    use nord_lle::route::{classify, Dest};
    let Some(log) = read("boot_log.jsonl") else {
        return;
    };
    let log = String::from_utf8(log).expect("utf-8 boot log");
    let (mut cores, mut l2) = (BTreeSet::new(), 0);
    for m in nord_lle::load::parse_boot_log(&log) {
        match classify(&m) {
            Dest::Core { comm, core, .. } => {
                cores.insert((comm, core));
            }
            Dest::L2 { .. } => l2 += 1,
            other => panic!("{m:?} is {other:?}"),
        }
    }
    let want = [
        (0, 1),
        (0, 2),
        (1, 1),
        (1, 2),
        (2, 1),
        (2, 2),
        (3, 0),
        (4, 0),
    ];
    assert_eq!(cores, want.into());
    assert!(l2 > 0, "L2 window stores");
}

#[test]
fn applying_the_sty_struct_fills_the_parameter_block_the_senders_read() {
    use nord_lle::sample_bind::{bind_samples, flagged_layers, LAYER_TABLE};
    let (Some(code), Some(sram)) = (read("arm/bank0_CODE.bin"), read("arm/bank0_SRAM.bin")) else {
        return;
    };
    let (ee, sample) = (
        read("arm/eeprom-sample.bin").expect("present"),
        read("arm/sample.nsmp4").expect("present"),
    );
    let mut a = Arm0::boot(&code, &sram, Some(&ee)).expect("boot");
    let m = &mut a.machine;
    let layers = flagged_layers(m);
    bind_samples(m, &sample).expect("bind");
    let block = |m: &mut nord_arm::machine::Machine| -> Vec<u32> {
        let at = m.read32(LAYER_TABLE + 4 * layers[0]) + sample_sty::BLOCK;
        (0..0x80).map(|i| m.read32(at + 4 * i)).collect()
    };
    let before = block(m);
    m.bus.capture_real_ports();
    m.bus.messages.clear();
    sample_sty::send_sty(m, &layers).expect("send");
    let after = block(m);
    assert_ne!(after, before, "the apply routine wrote nothing");
    // FNV-1a of the words the senders post, captured from this run (factory sample)
    let posted = m
        .bus
        .messages
        .iter()
        .flat_map(|x| [u32::from(x.comm), x.word1, x.word2])
        .fold(0xCBF2_9CE4_8422_2325u64, |h, w| {
            (h ^ u64::from(w)).wrapping_mul(0x0100_0000_01B3)
        });
    assert_eq!(posted, STY_POSTS, "{posted:#x}");
}

const STY_POSTS: u64 = 0xFF64_C134_6DA2_8C4D;
