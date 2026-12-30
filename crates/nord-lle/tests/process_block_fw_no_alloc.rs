//! [`LleEngine::process_block`] on the real images, wired as `lle_engine_run` wires a piano
//! program by default (firmware routing, shared FX FIR, PRU0 delay, sample DSP IIR, SMP page
//! refill, live DSP return), must not allocate once warm, through a key, its release and a second
//! key. ARM baseline tier, DSP interpreter.
//!
//! Needs `NS4_LLE_DIR` and the v1.66 factory bank (local, never committed, D20). Own test binary
//! because of the counting `#[global_allocator]`; counting is armed per thread.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::PathBuf;

use nord_core::cbin::Ns4BackupArchive;
use nord_core::lle_io::{LleEvent, LleInput};
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::engine::{LleEngine, Precision};
use nord_lle::load::{build_chips, master_volume_message, read_dir};
use nord_lle::piano_bind_at::PianoBindAtArm;
use nord_lle::resample::Resampler;
use nord_lle::scheduled::ScheduledMessagesArm;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

fn count() {
    if ARMED.try_with(Cell::get).unwrap_or(false) {
        let _ = COUNT.try_with(|c| c.set(c.get() + 1));
    }
}

// SAFETY: every call goes to the system allocator unchanged; the counter only adds.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        System.realloc(ptr, layout, size)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const PIANO: &str = "Piano/Grand/Astoria Grand Lrg 6.1.npno";
/// Frames of one host block and blocks of one phase (5,120 frames at 48 kHz).
const BLOCK: usize = 256;
const PHASE: usize = 20;

#[test]
fn a_warmed_up_process_block_on_the_real_images_does_not_allocate() {
    let Some(dir) = std::env::var_os("NS4_LLE_DIR").map(PathBuf::from) else {
        nord_testskip::skip("NS4_LLE_DIR not set");
        return;
    };
    let bank = std::env::var_os("NS4_FACTORY_BACKUP").map_or_else(
        || {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
        },
        PathBuf::from,
    );
    let Ok(archive) = Ns4BackupArchive::open(&bank) else {
        nord_testskip::skip("factory bank not found");
        return;
    };
    let images = read_dir(&dir).unwrap();
    let Some(im) = images.arm.as_ref() else {
        nord_testskip::skip("NS4_LLE_DIR has no ARM images");
        return;
    };
    let mut file = std::fs::File::open(&bank).unwrap();
    let npno = archive.read_entry(&mut file, PIANO).expect("piano");

    // the variable `lle_engine_run` sets as its default; this binary has no other test
    nord_lle::load::default_iir_accel_on();
    let chips = build_chips(&images).unwrap();
    let names: Vec<String> = chips.iter().map(|c| c.name.clone()).collect();
    let routes = nord_lle::fw_route::routes(&names).unwrap();
    let arm = Arm0::boot(&im.code, &im.sram, im.eeprom.as_deref()).unwrap();
    let arm: Box<dyn ArmHost> = Box::new(ScheduledMessagesArm::new(
        Box::new(arm),
        vec![(0, master_volume_message(127))],
    ));
    let arm: Box<dyn ArmHost> = Box::new(PianoBindAtArm::new(arm, npno.clone(), 200));
    let mut e = LleEngine::new(arm, chips, routes, Precision::Exact).unwrap();
    e.set_fw_routing(nord_lle::fw_route::plan_for(&dir, &images).unwrap())
        .unwrap();
    e.set_fx_fir().unwrap();
    e.set_pru_delay().unwrap();
    e.bind_smp(npno).unwrap();
    e.set_live_return().unwrap();
    e.prepare_block();

    let mut rs = Resampler::new(48_000).unwrap();
    let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
    let mut run = |e: &mut LleEngine<Box<dyn ArmHost>>, blocks: usize| {
        let mut peak = 0f32;
        for _ in 0..blocks {
            e.process_block(&mut rs, &mut l, &mut r);
            peak = l.iter().fold(peak, |p, x| p.max(x.abs()));
        }
        assert_eq!(e.fault(), None);
        peak
    };
    let key = |e: &mut LleEngine<Box<dyn ArmHost>>, note, on| {
        let (channel, velocity) = (0, if on { 100 } else { 0 });
        e.handle_event(if on {
            LleEvent::NoteOn {
                channel,
                note,
                velocity,
            }
        } else {
            LleEvent::NoteOff {
                channel,
                note,
                velocity,
            }
        });
    };
    // warm up with one whole key, so that every path has run once
    run(&mut e, 2 * PHASE);
    key(&mut e, 60, true);
    run(&mut e, PHASE);
    key(&mut e, 60, false);
    run(&mut e, PHASE);

    let phases = [
        ("idle", None),
        ("note on", Some((64, true))),
        ("held", None),
        ("note off", Some((64, false))),
        ("second note on", Some((60, true))),
    ];
    let mut loudest = 0f32;
    for (name, event) in phases {
        if let Some((note, on)) = event {
            key(&mut e, note, on);
        }
        COUNT.with(|c| c.set(0));
        ARMED.with(|a| a.set(true));
        let peak = run(&mut e, PHASE);
        ARMED.with(|a| a.set(false));
        assert_eq!(COUNT.with(Cell::get), 0, "{name}: allocator calls");
        loudest = loudest.max(peak);
    }
    assert!(loudest > 1e-3, "the run is silent: {loudest}");
}
