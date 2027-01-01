//! [`LleEngine::process_block`] with the real [`Arm0`] on synthetic ARM code must not allocate
//! once warm: ARM tick, predecode cache, DSP port capture, message drain, return-model sync and
//! routing. Own test binary because of the counting `#[global_allocator]`; counting is armed per
//! thread. No firmware and no chips (`engine_no_alloc.rs` covers the DSP passes).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use nord_arm::machine::sysbus::PORT2_BASE;
use nord_arm::machine::Machine;
use nord_lle::arm::Arm0;
use nord_lle::engine::{LleEngine, Precision};
use nord_lle::resample::Resampler;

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

fn allocations(f: impl FnOnce()) -> u64 {
    COUNT.with(|c| c.set(0));
    ARMED.with(|a| a.set(true));
    f();
    ARMED.with(|a| a.set(false));
    COUNT.with(Cell::get)
}

const CODE: u32 = 0xC000_0000;
/// A second code page, first executed after the warm-up.
const LATE: u32 = CODE + 0x1000;
/// A non-zero word here sends the program to [`LATE`].
const FLAG: u32 = 0x9000_0000;

/// Each pass: a store into the program's own page (the decode goes stale), one three-word DSP
/// port message, a delay of about 800 instructions, then the flag test.
const PROGRAM: [u32; 12] = [
    0xE58F_0038, // str r0, [pc, #56]   word 16 of this page
    0xE280_0001, // add r0, r0, #1
    0xE584_3000, // str r3, [r4]        port: address
    0xE584_5000, // str r5, [r4]        pad
    0xE584_0000, // str r0, [r4]        value
    0xE3A0_7E19, // mov r7, #400
    0xE257_7001, // subs r7, r7, #1
    0x1AFF_FFFD, // bne .-4
    0xE596_9000, // ldr r9, [r6]
    0xE359_0000, // cmp r9, #0
    0x0AFF_FFF4, // beq start
    0xE12F_FF18, // bx r8
];

fn arm0() -> Arm0 {
    let mut m = Machine::new();
    for page in [CODE, LATE] {
        for (i, w) in PROGRAM.iter().enumerate() {
            m.bus.mem.write32(page + 4 * i as u32, *w);
        }
    }
    m.bus.mem.map(PORT2_BASE, 0x1000);
    m.bus.mem.map(FLAG, 0x1000);
    (m.cpu.r[3], m.cpu.r[4]) = (0x2880_0010, PORT2_BASE + 0x20);
    (m.cpu.r[6], m.cpu.r[8]) = (FLAG, LATE);
    m.cpu.r[15] = CODE;
    let mut arm = Arm0::from_booted(m, 0);
    arm.tick_insns = 1_000;
    arm
}

#[test]
fn a_warmed_up_process_block_with_arm0_does_not_allocate() {
    let mut e = LleEngine::new(arm0(), vec![], vec![], Precision::Exact).unwrap();
    e.prepare_block();
    let mut rs = Resampler::new(48_000).unwrap();
    let (mut l, mut r) = ([0.0f32; 64], [0.0f32; 64]);
    e.process_block(&mut rs, &mut l, &mut r);

    let code = &e.arm.machine.code;
    let (decoded, live) = (code.decoded_pages, code.live_pages());
    let messages = e.stats.messages;
    let mut ticks = 0;
    let n = allocations(|| ticks = e.process_block(&mut rs, &mut l, &mut r).ticks);
    assert_eq!(n, 0, "stale page decoded again");
    let code = &e.arm.machine.code;
    assert!(ticks > 1_000 && e.fault().is_none(), "{ticks}");
    assert!(
        code.decoded_pages > decoded + ticks / 2,
        "the store made the page stale over and over"
    );
    assert!(e.stats.messages > messages + ticks / 2, "messages routed");

    // a counted ARM fault: its warning text is neither formatted nor printed inside a block
    let (resumed, _) = e.arm_warning_counts().unwrap();
    e.arm.machine.irq_time_resumed += 1;
    let n = allocations(|| {
        e.process_block(&mut rs, &mut l, &mut r);
    });
    assert_eq!(n, 0, "warning text");
    assert_eq!(e.arm_warning_counts().map(|c| c.0), Some(resumed + 1));

    e.arm.machine.bus.mem.write32(FLAG, 1);
    let n = allocations(|| {
        e.process_block(&mut rs, &mut l, &mut r);
    });
    assert_eq!(n, 0, "first decode of a page");
    assert_eq!(e.arm.machine.code.live_pages(), live + 1, "LATE ran");
    assert_eq!(e.arm.machine.cpu.r[15] >> 12, LATE >> 12);
}
