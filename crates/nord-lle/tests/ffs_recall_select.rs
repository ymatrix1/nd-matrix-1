//! What runs the firmware's sound select on a program recall (`docs/research/ffs-mount.md` s9,
//! OQ49, bean ns4-c3lg): a MIDI Program Change to another program, once the piano library is
//! listed. Needs the local images (`NS4_LLE_DIR` with `arm/bank0_CODE.bin`, `bank0_SRAM.bin`,
//! `eeprom-piano.bin`); prints `SKIPPED` without them. The piano file is synthetic.

mod ffs_addr;

use ffs_addr::at;
use nord_arm::machine::flash_dev::FlashDevice;
use nord_arm::machine::Hook;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::ffs_image::{lay_out, piano_file, SMP};

/// The core select method and the instruction after its call in the program layer loop.
const SELECT: u32 = 0xC00A_AA58;
const LAYER_LOOP_RETURN: u32 = 0xC011_FDFC;
/// The select's tail call that binds the slot.
const ACTIVATE: u32 = 0xC00A_3988;
const PC_TICK: u32 = 300;
const END_TICK: u32 = 1_200;

/// One boot: `listed` lays the piano on the flash, `program` is sent as a MIDI Program Change.
struct Run {
    /// Return address of every select call.
    selects: Vec<u32>,
    /// `[core + 4]` of every core the activation ran for.
    bound: Vec<u32>,
    /// [`LAYER_LOOP_RETURN`] in the booted image.
    loop_return: u32,
}

fn run(listed: bool, program: Option<u8>) -> Option<Run> {
    let dir = std::env::var("NS4_LLE_DIR").ok()?;
    let rd = |f: &str| std::fs::read(format!("{dir}/arm/{f}")).ok();
    let (code, sram, ee) = (
        rd("bank0_CODE.bin")?,
        rd("bank0_SRAM.bin")?,
        rd("eeprom-piano.bin")?,
    );
    let img = piano_file("Synth Piano.npno", 0x2000);
    let mut a = Arm0::boot_with(&code, &sram, Some(&ee), |m| {
        m.bus.capture_real_ports();
        m.install_dsp_return();
        let r = m.dsp_return.as_mut().unwrap();
        r.attach_flash(3, FlashDevice::sy());
        let mut smp = FlashDevice::smp();
        if listed {
            lay_out(&mut smp, SMP, 0, 1, &img);
        }
        r.attach_flash(4, smp);
        m.add_hook(m.layout.gpio_poll_pc, Hook::GpioReady);
        for pc in [SELECT, ACTIVATE] {
            m.add_hook(at(m, pc), Hook::CaptureCall);
        }
    })
    .expect("boot with the images present");
    let mut msgs = Vec::new();
    for t in 0..END_TICK {
        if let Some(p) = program.filter(|_| t == PC_TICK) {
            a.midi(&[0xC0, p]);
        }
        a.tick().expect("tick");
        msgs.clear();
        a.take_messages(&mut msgs);
    }
    let rows = |pc| {
        a.machine
            .call_captures
            .get(&at(&a.machine, pc))
            .cloned()
            .unwrap_or_default()
    };
    let selects = rows(SELECT).iter().map(|r| r[3]).collect();
    let cores: Vec<u32> = rows(ACTIVATE).iter().map(|r| r[0]).collect();
    let bound = cores.iter().map(|c| a.machine.read32(c + 4)).collect();
    let loop_return = at(&a.machine, LAYER_LOOP_RETURN);
    Some(Run {
        selects,
        bound,
        loop_return,
    })
}

macro_rules! run_or_skip {
    ($listed:expr, $program:expr) => {
        match run($listed, $program) {
            Some(r) => r,
            None => {
                nord_testskip::skip("NS4_LLE_DIR or eeprom-piano.bin missing");
                return;
            }
        }
    };
}

#[test]
fn a_program_change_runs_the_layer_loop_select_and_binds_the_listed_piano() {
    let r = run_or_skip!(true, Some(5));
    assert!(!r.selects.is_empty());
    assert!(
        r.selects.iter().all(|&lr| lr == r.loop_return),
        "{:x?}",
        r.selects
    );
    assert_eq!(r.bound.len(), r.selects.len());
    assert!(r.bound.iter().all(|&p| p != 0), "{:x?}", r.bound);
}

#[test]
fn the_boot_recall_and_a_change_to_the_current_program_do_not_select() {
    assert!(run_or_skip!(true, None).selects.is_empty());
    assert!(run_or_skip!(true, Some(0)).selects.is_empty());
}

#[test]
fn without_a_listed_piano_the_program_change_does_not_select() {
    assert!(run_or_skip!(false, Some(5)).selects.is_empty());
}
