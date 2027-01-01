//! A warmed-up IIR accelerator run must not allocate: the sample DSP starts one every interrupt,
//! and the LLE engine renders through it inside `process_block`. Own test binary because of the
//! counting `#[global_allocator]`; counting is armed per thread.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use nord_sharc::core::periph::iir_accel::{IirAccel, CHNPTR, CTL1};
use nord_sharc::core::periph::Bus;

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

/// DMA addresses are offsets from this internal memory base.
const DM: u32 = 0x8_0000;
const WORDS: usize = 0x1000;

/// Flat memory from `DM` on; it never allocates after it is built.
struct Mem(Vec<u32>);

impl Bus for Mem {
    fn read32(&mut self, a: u32) -> u32 {
        self.0[(a - DM) as usize]
    }
    fn write32(&mut self, a: u32, v: u32) {
        self.0[(a - DM) as usize] = v;
    }
}

const TCB: u32 = 0x100;
const COEF: u32 = 0x200;
const IN: u32 = 0x300;
const OUT: u32 = 0x400;
const EN: u32 = 1;
/// `EN`, one channel, `DMAEN`, and the state save (`SS`).
const GO: u32 = EN | (1 << 8) | (1 << 10);

#[test]
fn a_warmed_up_run_and_a_reload_do_not_allocate() {
    let mut m = Mem(vec![0; WORDS]);
    // one descriptor that chains to itself: two biquads, window 1
    let tcb = [TCB + 12, 0, 1, COEF, OUT, 1, 1, OUT, IN, 1, 1, IN, 1];
    m.0[TCB as usize..TCB as usize + tcb.len()].copy_from_slice(&tcb);
    // b0 = 0.5 in both sections
    for s in 0..2 {
        m.0[(COEF + 7 * s) as usize] = 0.5f32.to_bits();
    }
    m.0[IN as usize] = 1.0f32.to_bits();
    let mut a = IirAccel::default();
    a.write(CHNPTR, TCB + 12, &mut m);
    let run = |a: &mut IirAccel, m: &mut Mem| {
        a.write(CTL1, EN, m);
        a.write(CTL1, GO, m);
    };
    run(&mut a, &mut m);
    assert_eq!(f32::from_bits(m.0[OUT as usize]), 0.25, "the run works");

    let n = allocations(|| {
        for _ in 0..1_000 {
            run(&mut a, &mut m);
        }
        // a disable drops the coefficients; the next run loads them again
        a.write(CTL1, 0, &mut m);
        run(&mut a, &mut m);
    });
    assert_eq!(n, 0);
    assert_eq!((a.runs, a.loads, a.outputs), (1_002, 2, 1_002));
}
