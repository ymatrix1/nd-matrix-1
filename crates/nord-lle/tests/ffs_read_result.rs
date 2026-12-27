//! What the library's lookup and file read return, and what serves them (bean `ns4-c3lg`,
//! `docs/research/storage-medium.md`). Synthetic file content; needs the local images
//! (`NS4_LLE_DIR`), prints `SKIPPED` without them.

mod sy_flash_common;

use nord_arm::machine::library::device_image;
use nord_arm::machine::Stop;
use nord_lle::ffs_image::{lay_out, synthetic_file, SMP};
use sy_flash_common::*;

const BUF: u32 = OUT + 0x100;

#[test]
fn zero_is_success_and_the_bytes_come_through_the_smp_flash_read_service() {
    // VERIFIED (this test, run, OS v1.66): on a mounted volume the lookup and the read return 0
    // and the read delivers the file's bytes through the SMP's flash read service; for an entry
    // that does not exist both return a non zero code and nothing is read from the flash.
    let mut npno = vec![0u8; 0x2C];
    npno.extend(synthetic_file(0x2000, 5));
    let image = device_image(&npno, "Synth Piano");
    let Some(mut m) = boot_both(
        |_| {},
        |d| {
            lay_out(d, SMP, 0, 1, &image);
        },
    ) else {
        nord_testskip::skip("NS4_LLE_DIR not set or incomplete");
        return;
    };
    let dev = find_devices(&mut m, 0x2_0000, 0x1_FF00)[0].0;
    let (lookup, file_read) = (m.layout.dir_lookup, m.layout.file_read);
    let call = |m: &mut nord_arm::machine::Machine, pc: u32, args: &[u32], len: u32| {
        // the read takes its length on the stack, at the sp `call_preserving` will use
        let sp = m.reg(13).wrapping_sub(0x800) & !7;
        m.write32(sp, len);
        let served = m.dsp_return.as_ref().unwrap().served;
        let (r, stop) = m.call_preserving(pc, args, 50_000_000);
        assert!(matches!(stop, Stop::Until), "{stop:?}");
        (r, m.dsp_return.as_ref().unwrap().served - served)
    };
    assert_eq!(call(&mut m, lookup, &[dev, 1, OUT], 0).0, 0);

    let (at, len) = (0x400u32, 64u32);
    let (r, served) = call(&mut m, file_read, &[dev, 1, at, BUF], len);
    assert_eq!(r, 0);
    assert!(served > 0, "no flash read");
    let got: Vec<u8> = (0..len / 4)
        .flat_map(|i| m.read32(BUF + 4 * i).to_le_bytes())
        .collect();
    let want = &image[at as usize..(at + len) as usize];
    assert_eq!(got, want);

    let missing = call(&mut m, lookup, &[dev, 2, OUT], 0);
    assert_ne!(missing.0, 0);
    let read = call(&mut m, file_read, &[dev, 2, at, BUF], len);
    assert_ne!(read.0, 0);
    assert_eq!(read.1, 0, "a missing entry reads no flash");
    eprintln!("missing entry: lookup {}, read {}", missing.0, read.0);
}
