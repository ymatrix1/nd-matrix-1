//! A warmed-up engine step with the firmware routing of the tone chips into the FX cores, and the
//! SMP refill watcher, must not allocate. Own test binary because of the counting
//! `#[global_allocator]`; counting is armed per thread. Synthetic chips and plan, no firmware.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use nord_lle::arm::FakeArm;
use nord_lle::engine::{ChipNode, LleEngine, Precision};
use nord_lle::fw_route::plan::{Link, RxHalf};
use nord_lle::fw_route::smp::Slots;
use nord_lle::fw_route::{routes, Plan};
use nord_lle::smp_refill::{SmpRefill, NSTROKES_AT, STROKE_SIZE, STROKE_TABLE};
use nord_sharc::core::Core;
use nord_sharc::runner::audio_bus::BusNode;
use nord_sharc::runner::audio_bus_node::{CoreNode, OutTap};
use nord_sharc::runner::pass::PassConfig;
use nord_sharc::runner::pass_sched::{Engine, PassJob};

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

/// A core whose pass clears the mailbox (`DM(I0,M0) = 0`) and jumps back to its idle pc.
fn pass_node() -> Box<dyn BusNode> {
    let mut core = Core::new(&vec![0u8; 0x24_0000]);
    for (at, parcel) in (0x12_0000..).zip([0x9004u32, 0x0000, 0x06be, 0x0012, 0x0000]) {
        core.dm_write(at, parcel).unwrap();
    }
    core.pc = 0x12_0000;
    core.i[0] = 0xB_00E0;
    let job = PassJob {
        name: "pass".into(),
        core,
        cfg: PassConfig {
            trigger: 0xB_00E0,
            idle_pc: 0x12_0002,
            max_steps: 100,
            irq: None,
        },
        msgs: Vec::new(),
        msg_base: 0,
        ping_pong: None,
        fx: None,
        isr: None,
        engine: Engine::Interp,
    };
    let out = OutTap::Block {
        base: 0xB_0300,
        frames: 4,
        sign: 1.0,
    };
    Box::new(CoreNode::new(job, None, out, 1))
}

/// Three strips into FX core 1, the words of each alternating between the two FX cores.
fn plan() -> Plan {
    let link = |source, block: usize, tx: u32| {
        let half = |base: u32| (base..base + 80).collect::<Vec<u32>>();
        let rx = |base: u32| RxHalf {
            base,
            words: (0..80u32).map(|k| (k as usize % 2, base + k / 2)).collect(),
        };
        let at = 0x2_0000 + 0x100 * block as u32;
        Link {
            source,
            block,
            tx: [half(tx), half(tx + 80)],
            rx: [rx(at), rx(at + 0x800)],
        }
    };
    Plan {
        links: vec![
            link("org1", 0, 0x100),
            link("org2", 1, 0x200),
            link("pno2", 2, 0x300),
        ],
        sy: Vec::new(),
        smp: Slots([[0x500, 0x50A], [0x600, 0x60A]]),
        l2: Default::default(),
    }
}

fn engine() -> LleEngine<FakeArm> {
    let names = ["pno1", "pno2", "org1", "org2", "fx1", "fx2"];
    let chips = names
        .iter()
        .zip([(1, 1), (1, 2), (2, 1), (2, 2), (0, 1), (0, 2)])
        .map(|(name, (comm, core))| ChipNode {
            comm,
            core,
            name: (*name).into(),
            node: pass_node(),
        })
        .collect();
    let routes = routes(&names.map(String::from)).unwrap();
    let mut e = LleEngine::new(FakeArm::default(), chips, routes, Precision::Exact).unwrap();
    e.set_fw_routing_with(plan(), false, false).unwrap();
    e
}

#[test]
fn a_warmed_up_step_with_the_firmware_routing_does_not_allocate() {
    let mut e = engine();
    e.reserve_host(4096);
    e.run_ticks(64).unwrap();
    // the strips keep changing, so that every pass takes the new words
    let mut n = 0;
    for round in 1..=64u32 {
        for node in [1, 2, 3] {
            let c = e.bus.nodes_mut()[node].core_mut().unwrap();
            for tx in [0x100, 0x200, 0x300] {
                c.dm_write(tx + 1, round).unwrap();
                c.dm_write(tx + 81, round + 1).unwrap();
            }
        }
        n += allocations(|| e.run_ticks(4).unwrap());
    }
    assert_eq!(n, 0);
    assert!(e.host().left.len() > 200);
}

#[test]
fn a_warmed_up_refill_watcher_does_not_allocate() {
    // a header only file of two strokes, frame counts 100 and 200
    let mut npno = vec![0u8; STROKE_TABLE + 2 * STROKE_SIZE];
    npno[NSTROKES_AT..NSTROKES_AT + 2].copy_from_slice(&2u16.to_be_bytes());
    for (k, frames) in [100u32, 200].into_iter().enumerate() {
        let at = STROKE_TABLE + k * STROKE_SIZE;
        // offset on the page grid: 1022 v - 148 - 0x2C (one channel)
        npno[at + 8..at + 12].copy_from_slice(&(1022 * (k as u32 + 1) - 192).to_be_bytes());
        npno[at + 0x0E..at + 0x12].copy_from_slice(&frames.to_be_bytes());
    }
    let mut r = SmpRefill::new(&npno).unwrap();
    let n = allocations(|| {
        for word in 0..2_000u32 {
            r.observe(0x9_0000 + word, word);
        }
        for (frames, page) in [(100, 1), (200, 2)] {
            r.observe(0x9_8000, 5);
            r.observe(0x9_8001, page);
            r.observe(0x9_8002, frames);
        }
    });
    assert_eq!(n, 0);
    assert_eq!(r.announced(), [0, 1]);
}
