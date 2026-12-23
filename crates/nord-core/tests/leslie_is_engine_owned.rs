//! D483: the firmware Leslie belongs to the engine, not to a program. Snapshots and clipboards do
//! not copy it, and after undo, paste, swap or Layer Init switching it off and on makes no
//! allocator call. Its own test binary with a counting `#[global_allocator]`, armed per thread.

use nord_core::engine::{LayerInitTarget, Stage4Engine, StateMask};
use nord_core::morph::LayerId;
use nord_core::render_opts::FirmwareOptions;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static EVENTS: Cell<usize> = const { Cell::new(0) };
    static BYTES: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

fn note_event(bytes: usize) {
    let _ = ARMED.try_with(|armed| {
        if armed.get() {
            let _ = EVENTS.try_with(|n| n.set(n.get() + 1));
            let _ = BYTES.try_with(|n| n.set(n.get() + bytes));
        }
    });
}

// SAFETY: forwards unchanged arguments to `System`; counting touches only const thread-locals.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_event(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note_event(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_event(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        note_event(0);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Runs `f` counted; returns (allocator calls, bytes requested).
fn counted<T>(f: impl FnOnce() -> T) -> (T, usize, usize) {
    EVENTS.with(|n| n.set(0));
    BYTES.with(|n| n.set(0));
    ARMED.with(|a| a.set(true));
    let out = f();
    ARMED.with(|a| a.set(false));
    (out, EVENTS.with(Cell::get), BYTES.with(Cell::get))
}

fn options(on: bool) -> FirmwareOptions {
    FirmwareOptions {
        leslie_firmware: on,
        ..FirmwareOptions::default()
    }
}

#[test]
fn snapshots_and_clipboards_do_not_copy_the_processors() {
    let plain = Stage4Engine::new(48_000.0);
    let mut reserved = Stage4Engine::new(48_000.0);
    reserved.reserve_audio_stages();
    let (_a, _, plain_bytes) = counted(|| plain.capture_state());
    let (_b, _, parked_bytes) = counted(|| reserved.capture_state());
    assert_eq!(parked_bytes, plain_bytes, "Leslie off");
    let (_c, _, plain_clip) = counted(|| plain.capture_layer(LayerId::OrganA));
    let (_d, _, parked_clip) = counted(|| reserved.capture_layer(LayerId::OrganA));
    assert_eq!(parked_clip, plain_clip, "Leslie off, one layer");
    options(true).apply_exact(&mut reserved);
    let state = reserved.capture_state();
    let mut other = Stage4Engine::new(48_000.0);
    other.apply_state(state);
    assert!(
        other.organ_a.leslie_fw.is_none(),
        "a stored program carries no processor"
    );
}

/// Switching the Leslie off and on after `edit` allocates nothing.
fn stays_reserved(name: &str, leslie_on: bool, edit: impl FnOnce(&mut Stage4Engine)) {
    let mut e = Stage4Engine::new(48_000.0);
    e.reserve_audio_stages();
    options(leslie_on).apply_exact(&mut e);
    edit(&mut e);
    assert_eq!(
        e.organ_a.leslie_fw.is_some(),
        leslie_on,
        "{name}: the edit changed the Leslie option"
    );
    let ((), calls, _) = counted(|| {
        options(false).apply_exact(&mut e);
        options(true).apply_exact(&mut e);
    });
    assert_eq!(calls, 0, "{name}, Leslie on = {leslie_on}");
    assert!(e.organ_a.leslie_fw.is_some() && e.organ_b.leslie_fw.is_some());
}

#[test]
fn a_layer_swapped_in_from_the_shadow_keeps_the_live_processors() {
    for on in [false, true] {
        stays_reserved("swap_state", on, |e| {
            let mut shadow = Stage4Engine::new(48_000.0);
            shadow.layer_init(LayerInitTarget::OrganAb);
            let mut state = shadow.capture_state();
            e.swap_state(&mut state, StateMask::ALL);
        });
    }
}

/// The `TO ROTARY` bus (`--leslie-bus firmware`) keeps its processor, with its state, through
/// Layer Init, Sound Init, Undo, Redo and the program handoff; switching it and playing a routed layer make no allocator call.
#[test]
fn the_rotary_bus_processor_survives_layer_init_and_undo_without_allocating() {
    let bus = |on| FirmwareOptions {
        leslie_bus: on,
        ..FirmwareOptions::default()
    };
    let mut e = Stage4Engine::new(48_000.0);
    e.reserve_audio_stages();
    let ((), calls, _) = counted(|| bus(true).apply_exact(&mut e));
    assert_eq!(calls, 0, "switching on a reserved engine");
    let processor = |e: &Stage4Engine| e.rotary_bus_leslie().map(std::ptr::from_ref);
    let first = processor(&e).expect("on");
    for target in [
        LayerInitTarget::All,
        LayerInitTarget::OrganAb,
        LayerInitTarget::SynthA,
    ] {
        e.layer_init(target);
        assert_eq!(processor(&e), Some(first), "{target:?}");
        e.undo();
        assert_eq!(processor(&e), Some(first), "undo {target:?}");
        e.redo();
        assert_eq!(processor(&e), Some(first), "redo {target:?}");
    }
    e.sound_init(0);
    assert_eq!(processor(&e), Some(first), "Sound Init");
    e.undo();
    assert_eq!(processor(&e), Some(first), "undo Sound Init");
    // the audio thread handoff of a whole program, there and back
    let mut state = Stage4Engine::new(48_000.0).capture_state();
    for pass in ["handoff", "handoff back"] {
        let ((), calls, _) = counted(|| e.swap_state(&mut state, StateMask::ALL));
        assert_eq!(calls, 0, "{pass}");
        assert_eq!(processor(&e), Some(first), "{pass}");
    }
    e.layer_init(LayerInitTarget::All);
    e.piano_a.note_on(60, 100);
    e.fx_chains[LayerId::PianoA as usize].amp_cabinet = nord_core::fx::AmpCabinet::ToRotary;
    let (mut l, mut r) = ([0.0f32; 64], [0.0f32; 64]);
    e.process_block(&mut l, &mut r);
    let ((), calls, _) = counted(|| {
        for _ in 0..64 {
            e.process_block(&mut l, &mut r);
        }
    });
    assert_eq!(calls, 0, "audio path");
    let ((), calls, _) = counted(|| {
        bus(false).apply_exact(&mut e);
        bus(true).apply_exact(&mut e);
    });
    assert_eq!(calls, 0, "off and on again");
    assert_eq!(processor(&e), Some(first));
}

#[test]
fn replacing_organ_layers_keeps_the_processors_with_the_engine() {
    for on in [false, true] {
        stays_reserved("init organ", on, |e| e.layer_init(LayerInitTarget::OrganAb));
        stays_reserved("init all", on, |e| e.layer_init(LayerInitTarget::All));
        stays_reserved("undo init", on, |e| {
            e.layer_init(LayerInitTarget::All);
            e.undo();
        });
        stays_reserved("apply a state without it", on, |e| {
            let other = Stage4Engine::new(48_000.0);
            e.apply_state(other.capture_state());
        });
        stays_reserved("swap layers", on, |e| {
            e.swap_layers(LayerId::OrganA, LayerId::OrganB)
                .expect("organ with organ");
        });
        stays_reserved("paste", on, |e| {
            e.copy_layer(LayerId::OrganA);
            e.paste_layer(LayerId::OrganB).expect("organ to organ");
        });
    }
}
