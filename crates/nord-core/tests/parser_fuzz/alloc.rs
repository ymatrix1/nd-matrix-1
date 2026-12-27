//! A global allocator that records the largest single request of the armed thread.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// Requests above this are refused, so a bad size fails the test instead of exhausting the host.
const HARD_CAP: usize = 1 << 30;

thread_local! {
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

struct Recording;

fn note(size: usize) -> bool {
    let _ = LARGEST.try_with(|c| c.set(c.get().max(size)));
    size <= HARD_CAP
}

// SAFETY: every method forwards to `System` or returns null, which `GlobalAlloc` allows.
unsafe impl GlobalAlloc for Recording {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !note(layout.size()) {
            return std::ptr::null_mut();
        }
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !note(layout.size()) {
            return std::ptr::null_mut();
        }
        System.alloc_zeroed(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if !note(size) {
            return std::ptr::null_mut();
        }
        System.realloc(ptr, layout, size)
    }
}

#[global_allocator]
static ALLOCATOR: Recording = Recording;

/// The largest single request `f` made on this thread.
pub fn largest_request(f: impl FnOnce()) -> usize {
    LARGEST.with(|c| c.set(0));
    f();
    LARGEST.with(Cell::get)
}

/// The most one request may ask for when parsing `len` input bytes. ASSUMED: decoded audio is
/// at most 32 `f32` bytes per input byte (1 bit per sample); 1 MiB covers fixed tables.
pub fn limit(len: usize) -> usize {
    (1 << 20) + 64 * len
}

#[test]
fn the_largest_request_is_recorded() {
    let n = largest_request(|| drop(std::hint::black_box(Vec::<u8>::with_capacity(5 << 20))));
    assert_eq!(n, 5 << 20);
}
