//! Synthetic files laid out as SMP flash blocks, mounted by the ARM's own boot
//! (`docs/research/ffs-mount.md`). No vendor bytes: the content is `ffs_image::synthetic_file`.
//! Needs the local images (`NS4_LLE_DIR`); prints `SKIPPED` without them.
//!
//! In the `VERIFIED` comments below the claim is what the assertions read; code addresses and pcs
//! that no assertion reads are context from listings, not verified by the test.

mod sy_flash_common;

use nord_arm::machine::library::device_image;
use nord_arm::machine::Stop;
use nord_lle::ffs_image::{
    blocks_for, lay_out, locate_all, piano_file, synthetic_file, SMP, SMP_REGION1_BLOCKS,
    SMP_REGION1_FIRST,
};
use sy_flash_common::*;

const SMP_BLOCK_BYTES: u32 = 0x2_0000;
const SMP_DATA_BYTES: u32 = 0x1_FF00;

/// A synthetic piano library file as the firmware's device image (header, then the body).
fn piano_image(body: usize) -> Vec<u8> {
    let mut npno = vec![0u8; 0x2C];
    npno.extend(synthetic_file(body, 5));
    device_image(&npno, "Synth Piano")
}

#[test]
fn a_one_block_smp_file_is_mounted_and_the_lookup_serves_it() {
    // VERIFIED (this test, run): one block keyed `(1, 0)` laid out with the SMP geometry (stride
    // `0x10000` halfwords, header `0x80` halfwords) is counted in the `[dir + 0x14]` class of the
    // first SMP device (volume 0 of the sound library managers) and the lookup returns 0.
    let image = piano_image(0x2000);
    let mut blocks = 0;
    let Some(mut m) = boot_both(|_| {}, |d| blocks = lay_out(d, SMP, 0, 1, &image)) else {
        nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
        return;
    };
    assert_eq!(blocks, 1);
    let devs = find_devices(&mut m, SMP_BLOCK_BYTES, SMP_DATA_BYTES);
    assert_eq!(devs.len(), 2, "the two SMP block tables");
    let (dev, dir) = devs[0];
    assert_eq!((m.read32(dir + 0x10), m.read32(dir + 0x14)), (0, 1));
    assert_eq!(
        m.read32(devs[1].1 + 0x14),
        0,
        "the 112 block region is empty"
    );
    let lookup = m.layout.dir_lookup;
    let (r, stop) = m.call_preserving(lookup, &[dev, 1, OUT], 50_000_000);
    assert!(matches!(stop, Stop::Until), "{stop:?}");
    assert_eq!(r, 0);
    assert_eq!(m.read32(OUT), 1 << 16);
    assert_eq!(m.read32(OUT + 4), image.len() as u32);
}

#[test]
fn a_two_block_smp_file_mounts_once_the_smp_service_and_go_word_are_answered() {
    // VERIFIED (this test, run): the file header of a group is read through the SMP flash read
    // service (`DM(0xB637B)` halfword address, `DM(0xB637C)` word count, staging `DM(0x96000..)`,
    // no claim word) and the check starts the SMP checksum job at `DM(0x9409F)`. Without the SMP
    // mailbox the header reads zero, the block count disagrees with the group and the blocks are
    // re-classed (`+0x10 = 2`); without the go word clear the boot stalls at pc `0xC0248958`.
    let image = piano_image(0x30000);
    let mut blocks = 0;
    let Some(mut m) = boot_both(|_| {}, |d| blocks = lay_out(d, SMP, 0, 1, &image)) else {
        nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
        return;
    };
    assert_eq!(blocks, blocks_for(SMP, image.len()));
    assert_eq!(blocks, 2);
    let devs = find_devices(&mut m, SMP_BLOCK_BYTES, SMP_DATA_BYTES);
    let (dev, dir) = devs[0];
    assert_eq!((m.read32(dir + 0x10), m.read32(dir + 0x14)), (0, 2));
    assert!(
        !m.call_captures.contains_key(&at(&m, RETIRE)),
        "no re-class"
    );
    let d = m.dsp_return.as_ref().unwrap();
    assert_eq!(d.cks_jobs, 1);
    assert!(d.served > 0);
    // the ARM sends (halfword address = byte position / 2, word count = bytes / 4): the 16 byte
    // stream head at byte 0x100 of the block, then the file bytes right behind it at byte 0x110
    let smp: Vec<(u32, u32)> = m
        .bus
        .messages
        .iter()
        .filter(|x| x.comm == 4 && x.path == 1)
        .map(|x| (x.word1, x.word2))
        .collect();
    for (halfword, words) in [(0x80, 4), (0x88, 0x2C)] {
        let read = [(0xB637B, halfword), (0xB637C, words)];
        assert!(
            smp.windows(2).any(|w| w == read),
            "no read of {words:#x} words at halfword {halfword:#x}"
        );
    }
    let lookup = m.layout.dir_lookup;
    let (r, stop) = m.call_preserving(lookup, &[dev, 1, OUT], 50_000_000);
    assert!(matches!(stop, Stop::Until), "{stop:?}");
    assert_eq!(r, 0);
    let desc: Vec<u32> = (0..5).map(|i| m.read32(OUT + 4 * i)).collect();
    assert_eq!(
        (desc[0], desc[1], desc[4]),
        (1 << 16, image.len() as u32, 2)
    );
}

/// `(table counts, (lookup return, id word, length), image length)`.
type Mounted = ([u32; 2], (u32, u32, u32), usize);

/// Boots with a one or two block file at `first` and returns each SMP table's `[dir + 0x14]` count
/// and the lookup of id 1 on the second table: `(return code, descriptor id word, length)`.
fn mount_at(first: u32, body: usize) -> Option<Mounted> {
    let image = piano_image(body);
    let mut m = boot_both(
        |_| {},
        |d| {
            lay_out(d, SMP, first, 1, &image);
        },
    )?;
    let devs = find_devices(&mut m, SMP_BLOCK_BYTES, SMP_DATA_BYTES);
    let counts = [0, 1].map(|i| m.read32(devs[i].1 + 0x14));
    let lookup = m.layout.dir_lookup;
    let (r, stop) = m.call_preserving(lookup, &[devs[1].0, 1, OUT], 50_000_000);
    assert!(matches!(stop, Stop::Until), "{stop:?}");
    Some((counts, (r, m.read32(OUT), m.read32(OUT + 4)), image.len()))
}

#[test]
fn a_file_in_the_second_smp_region_is_mounted_on_volume_1() {
    // VERIFIED (this test, run, OS v1.66 and v1.68): the second SMP block table starts at flash
    // word `0x3F200000` with the same block stride and header length as the first. A file laid out
    // there is counted and served on the second table only, one block and two blocks (the second
    // goes through the SMP read service). The descriptor's id word is `id << 16 | 1` here, `id << 16`
    // on the first table.
    for body in [0x2000, 0x30000] {
        let Some((counts, (r, id, len), size)) = mount_at(SMP_REGION1_FIRST, body) else {
            nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
            return;
        };
        assert_eq!(counts, [0, blocks_for(SMP, size)]);
        assert_eq!((r, id, len as usize), (0, 1 << 16 | 1, size));
    }
}

#[test]
fn the_second_smp_region_is_112_blocks_long() {
    // VERIFIED (this test, run, OS v1.66 and v1.68): the last block of the table is mounted, the
    // block before the base and the block after the end belong to neither table (lookup code 6).
    let last = SMP_REGION1_FIRST + SMP_REGION1_BLOCKS - 1;
    let Some((counts, (r, _, _), _)) = mount_at(last, 0x2000) else {
        nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
        return;
    };
    assert_eq!((counts, r), ([0, 1], 0), "last block");
    for first in [SMP_REGION1_FIRST - 1, last + 1] {
        let (counts, (r, _, _), _) = mount_at(first, 0x2000).expect("boot");
        assert_eq!((counts, r), ([0, 0], 6), "block {first:#x}");
    }
}

/// Sound id `[slot + 0x6420]` of the one piano list entry after a boot with a `piano_file` laid
/// out from block `first`.
fn listed_id(first: u32) -> Option<u32> {
    let image = piano_file("Synth Piano.npno", 0x2000);
    let list_add = 0xC00B_90F8;
    let mut m = boot_hooked(
        |_| {},
        |d| {
            lay_out(d, SMP, first, 1, &image);
        },
        &[list_add],
    )?;
    let calls = &m.call_captures[&at(&m, list_add)];
    assert_eq!(calls.len(), 1);
    let list = calls[0][0];
    assert_eq!(m.read32(list), 1, "one list entry");
    let table = m.read32(list + 8);
    let array = m.read32(table);
    let slot = m.read32(array);
    assert_eq!(m.read32(slot + 0x64C0), 0, "Piano is ok");
    Some(m.read32(slot + 0x6420))
}

#[test]
fn the_library_walk_lists_a_piano_from_the_second_region() {
    // VERIFIED (this test, run, OS v1.66 and v1.68): a `piano_file` on the second table gets one
    // entry in the same piano list, state "Piano is ok", with sound id `0x4001` (`1` on the first).
    let Some(second) = listed_id(SMP_REGION1_FIRST) else {
        nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
        return;
    };
    assert_eq!(listed_id(0).expect("boot"), 1);
    assert_eq!(second, 0x4001);
}

/// Boots with `image` laid out from block 0, plus `extra` more blocks of the same file, and
/// returns `([dir + 0x14], re-classed)`.
fn mount_with_extra(image: &[u8], extra: u32) -> Option<(u32, bool)> {
    let mut m = boot_both(
        |_| {},
        |d| {
            let blocks = lay_out(d, SMP, 0, 1, image);
            for b in blocks..blocks + extra {
                nord_lle::ffs_image::header(d, SMP, b, 1, b);
            }
        },
    )?;
    let dir = find_devices(&mut m, SMP_BLOCK_BYTES, SMP_DATA_BYTES)[0].1;
    let retired = m.call_captures.contains_key(&at(&m, RETIRE));
    Some((m.read32(dir + 0x14), retired))
}

#[test]
fn the_block_count_check_counts_a_sixteen_byte_smp_stream_head() {
    // VERIFIED (this test, run, OS v1.66 and v1.68): a file 16 bytes short of a block is one
    // block, one byte more is two. The check is strict: one block too many re-classes the file.
    let piano = |short: usize| {
        let header = piano_file("Synth Piano.npno", 0x700).len() - 0x700;
        piano_file("Synth Piano.npno", SMP.data_bytes - short - header)
    };
    let Some(one) = mount_with_extra(&piano(SMP.head_bytes), 0) else {
        nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
        return;
    };
    assert_eq!(one, (1, false));
    assert_eq!(
        mount_with_extra(&piano(SMP.head_bytes - 1), 0),
        Some((2, false))
    );
    assert_eq!(mount_with_extra(&piano(SMP.head_bytes), 1), Some((0, true)));
}

#[test]
fn a_file_of_more_than_256_blocks_mounts() {
    // VERIFIED (this test, run, OS v1.66 and v1.68): the sequence halfword is a 16 bit byte swap,
    // so block 256 and later keep their order. A `seq << 8` header lost the whole file here.
    let image = piano_image(256 * SMP.data_bytes);
    let Some(got) = mount_with_extra(&image, 0) else {
        nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
        return;
    };
    assert_eq!(got, (blocks_for(SMP, image.len()), false));
    assert!(got.0 > 256);
}

#[test]
fn the_firmware_reads_the_mounted_smp_file_itself_at_boot() {
    // VERIFIED (this test, run): with a file mounted the boot's own library code looks up entry 1
    // on the SMP device (callers `0xC0239B78`, `0xC023A0A0`, `0xC00BA294`) and reads its header
    // (`0xC0094EA0`, three more reads), and without the file it only asks the other storage.
    // NOT reached: the sound manager load (`0xC00C0444`), the select (`0xC00AAA58`) and the sample
    // loader (`0xC01D710C`): no pair is sent to the SMP and no sample is selected (the turn that reaches select is in s4 of the note, `ffs_library_list.rs`).
    let image = piano_image(0x2000);
    let count = |m: &nord_arm::machine::Machine, pc: u32, dev: u32| {
        m.call_captures
            .get(&pc)
            .map_or(0, |v| v.iter().filter(|c| c[0] == dev).count())
    };
    let Some(mut with) = boot_both(
        |_| {},
        |d| {
            lay_out(d, SMP, 0, 1, &image);
        },
    ) else {
        nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
        return;
    };
    let without = boot_both(|_| {}, |_| {}).expect("boot");
    let dev = find_devices(&mut with, SMP_BLOCK_BYTES, SMP_DATA_BYTES)[0].0;
    let lookup = with.layout.dir_lookup;
    let file_read = with.layout.file_read;
    assert!(count(&with, lookup, dev) >= 3, "lookups on the SMP volume");
    assert!(count(&with, file_read, dev) >= 3, "header reads on it");
    assert_eq!(count(&without, lookup, dev), 0);
    for pc in [
        with.layout.sound_loader,
        with.layout.sound_select,
        at(&with, 0xC01D_710C),
    ] {
        assert!(!with.call_captures.contains_key(&pc), "{pc:x} not reached");
    }
}

#[test]
fn the_ffs_entry_points_are_found_by_their_code_signature() {
    // VERIFIED (this test, run): each signature is unique in the v1.66 and v1.68 images and gives the
    // address the format notes use (translated for v1.68); another OS version fails with a message that names the entry point.
    let Ok(dir) = std::env::var("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR not set");
        return;
    };
    let Ok(code) = std::fs::read(format!("{dir}/arm/bank0_CODE.bin")) else {
        nord_testskip::skip("bank0_CODE.bin missing");
        return;
    };
    let found = locate_all(&code, 0xC000_0000).expect("signatures");
    let version = nord_arm::machine::layout::Layout::resolve(&code)
        .expect("layout")
        .layout
        .version;
    assert_eq!(
        found,
        [LOOKUP, 0xC005_07A4, RETIRE].map(|a| sy_flash_common::ffs_addr::at_version(version, a))
    );
}
