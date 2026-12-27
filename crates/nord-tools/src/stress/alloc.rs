//! Allocation counter for the audio calls. The binary installs a global allocator that calls
//! [`note`]; counting is per thread and only while [`counted`] runs.

use std::cell::Cell;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static CALLS: Cell<u64> = const { Cell::new(0) };
}

/// One allocator call (alloc, realloc or free). Never allocates.
pub fn note() {
    let _ = ARMED.try_with(|a| {
        if a.get() {
            let _ = CALLS.try_with(|c| c.set(c.get() + 1));
        }
    });
}

/// Runs `f` and adds the allocator calls it makes on this thread to `total`.
pub fn counted<T>(total: &mut u64, f: impl FnOnce() -> T) -> T {
    CALLS.with(|c| c.set(0));
    ARMED.with(|a| a.set(true));
    let out = f();
    ARMED.with(|a| a.set(false));
    *total += CALLS.with(Cell::get);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_calls_inside_counted_are_added() {
        let mut total = 0;
        note();
        counted(&mut total, || {
            note();
            note();
        });
        note();
        assert_eq!(total, 2);
    }
}
