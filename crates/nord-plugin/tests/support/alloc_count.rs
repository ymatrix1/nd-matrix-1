//! Counting `#[global_allocator]` of the allocation tests (TD-38). It counts the allocator calls of
//! the thread that called [`start`] and of every FX pool worker ([`is_fx_worker`]), which run FX
//! jobs of the same block.

use nord_core::fx_pool::is_fx_worker;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static EVENTS: Cell<usize> = const { Cell::new(0) };
    static WORKERS_AT_START: Cell<usize> = const { Cell::new(0) };
}

/// Calls on any worker so far. Never reset: tests of one binary run in parallel and share the
/// pool, so each window takes the difference.
static WORKER_EVENTS: AtomicUsize = AtomicUsize::new(0);

struct Counting;

fn note_event() {
    let _ = ARMED.try_with(|armed| {
        if armed.get() {
            let _ = EVENTS.try_with(|n| n.set(n.get() + 1));
        }
    });
    if is_fx_worker() {
        WORKER_EVENTS.fetch_add(1, Ordering::SeqCst);
    }
}

// SAFETY: forwards unchanged arguments to `System`; counting touches only const thread-locals
// and an atomic.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_event();
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note_event();
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_event();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        note_event();
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Starts counting on this thread and the workers.
pub fn start() {
    EVENTS.with(|n| n.set(0));
    WORKERS_AT_START.with(|n| n.set(WORKER_EVENTS.load(Ordering::SeqCst)));
    ARMED.with(|a| a.set(true));
}

/// Stops counting; returns the allocator calls since [`start`].
pub fn stop() -> usize {
    ARMED.with(|a| a.set(false));
    let workers = WORKER_EVENTS.load(Ordering::SeqCst) - WORKERS_AT_START.with(Cell::get);
    EVENTS.with(Cell::get) + workers
}
