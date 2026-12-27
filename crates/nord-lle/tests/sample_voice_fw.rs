//! The firmware starts a program's own sample voices when the library flash holds them
//! (`docs/research/sample-sy-slots.md` s6, beans ns4-9qat, ns4-jejc). Local only: needs
//! `NS4_LLE_DIR` (with `arm/bank0_CODE.bin`, `bank0_SRAM.bin`, `eeprom.bin`) and
//! `NS4_LLE_FLASH_IMAGE` (the factory backup); prints `SKIPPED` without them. OS v1.66.

use nord_arm::machine::idle::IdleStats;
use nord_arm::machine::{Hook, Machine};
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::{library_flash, program_store};

/// SY voice entry word of a note: the DSP `GO` address the ARM posts (`golden-audio.md`).
const GO: u32 = 0x1C_084C;
/// Frame word of the first voice record (`rec+0x33`, `sample-sy-slots.md` s2): the pair of the SY
/// frame the voice writes.
const FRAME_WORD: u32 = 0x9_2433;
const NOTE_TICK: u64 = 100;

/// `(ticks and addresses of the `GO` posts, first frame word)`.
type Voices = (Vec<(u64, u32)>, Option<u32>);

/// Boots with factory program `(bank, location)` and its `samples` laid out first, holds note 60
/// and returns `(tick after the note, DSP address)` of every SY `GO`, and the first
/// [`FRAME_WORD`] value.
fn voices(at: (u16, u16), samples: &str, ticks: u64) -> Option<Voices> {
    let dir = std::env::var("NS4_LLE_DIR").ok()?;
    let rd = |f: &str| std::fs::read(format!("{dir}/arm/{f}")).ok();
    let (code, sram, template) = (
        rd("bank0_CODE.bin")?,
        rd("bank0_SRAM.bin")?,
        rd("eeprom.bin")?,
    );
    let backup = library_flash::path_from_env()?;
    let eeprom = program_store::from_backup(&template, &backup, at.0, at.1).expect("program");
    let mut m = Machine::new();
    m.prepare_system(&code, &sram).expect("init array");
    m.bus.i2c.as_mut().expect("i2c").load_image(&eeprom);
    m.bus.capture_real_ports();
    library_flash::install_with(&mut m, &backup, samples).expect("library flash");
    m.add_hook(m.layout.gpio_poll_pc, Hook::GpioReady);
    m.add_hook(m.layout.status_poll_pc, Hook::StatusReady);
    let (n, _, _) = m.boot_system(15_000_000_000, &mut IdleStats::default());
    let mut arm = Arm0::from_booted(m, n);
    // the sample voice update waits on the tick word inside the timer handler (lle-flash-reads 3b)
    arm.machine.irq_tick_step = 1;
    let (mut msgs, mut out, mut word) = (Vec::new(), Vec::new(), None);
    for t in 0..NOTE_TICK + ticks {
        if t == NOTE_TICK {
            arm.midi(&[0x90, 60, 100]);
        }
        arm.tick().expect("tick");
        msgs.clear();
        arm.take_messages(&mut msgs);
        out.extend(
            msgs.iter()
                .filter(|x| x.comm == 3 && x.word2 == GO)
                .map(|x| (t - NOTE_TICK, x.word1)),
        );
        word = word.or_else(|| {
            msgs.iter()
                .find(|x| t >= NOTE_TICK && x.comm == 3 && x.word1 == FRAME_WORD)
                .map(|x| x.word2)
        });
    }
    Some((out, word))
}

macro_rules! voices_or_skip {
    ($at:expr, $samples:expr, $ticks:expr) => {
        match voices($at, $samples, $ticks) {
            Some(v) => v,
            None => {
                nord_testskip::skip("NS4_LLE_DIR or NS4_LLE_FLASH_IMAGE missing");
                return;
            }
        }
    };
}

/// Factory `(bank, location)`, zero based: F "Glass Pad", F "Unclocked Pad", C "Hangar Choir".
const GLASS_PAD: (u16, u16) = (5, 20);
const UNCLOCKED_PAD: (u16, u16) = (5, 29);
const HANGAR_CHOIR: (u16, u16) = (2, 15);

#[test]
fn a_layer_b_sample_starts_a_voice_only_when_its_file_is_on_the_flash() {
    let (got, word) = voices_or_skip!(GLASS_PAD, "Wine Glasses Mellotron", 200);
    println!("Glass Pad {got:x?} frame word {word:x?}");
    assert_eq!(word, Some(2));
    assert!(!got.is_empty() && got.iter().all(|v| v.0 < 10), "{got:x?}");
    // the control: in archive order the sample sorts past the end of the SY table
    let (without, _) = voices_or_skip!(GLASS_PAD, "", 200);
    assert!(without.is_empty(), "{without:x?}");
}

#[test]
fn the_choir_starts_a_voice_from_its_own_samples() {
    let (got, _) = voices_or_skip!(HANGAR_CHOIR, "Men+Women Ah|Men+Women Mm", 200);
    println!("Hangar Choir {got:x?}");
    assert!(!got.is_empty() && got.iter().all(|v| v.0 < 10), "{got:x?}");
}

#[test]
fn the_unclocked_pad_sample_voice_waits_for_the_first_arp_step() {
    let (got, word) = voices_or_skip!(UNCLOCKED_PAD, "Small Chimes", 30_000);
    println!("Unclocked Pad {got:x?} frame word {word:x?}");
    assert_eq!(word, Some(0x18));
    // 8,964 ticks of 1/24,000 s is 0.37 s after the key; each step takes the next voice record
    assert_eq!(
        got,
        [(8_964, 0x92414), (18_004, 0x9244C), (27_044, 0x92484)]
    );
}
