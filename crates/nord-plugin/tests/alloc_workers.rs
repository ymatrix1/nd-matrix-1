//! The counting allocator sees the FX pool workers (TD-38). Its own test binary: a worker's
//! allocation counts in every open window of the process, so it must not run beside other tests.

#[path = "support/alloc_count.rs"]
mod alloc_count;

use nord_core::fx_pool::{is_fx_worker, FxPool};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn an_allocation_on_an_fx_worker_is_counted() {
    // Both tasks wait for each other, so one of them runs on a worker. A spin, not a
    // `std::sync::Barrier`: on macOS its mutex and condvar allocate on first use, inside the window.
    static ARRIVED: AtomicUsize = AtomicUsize::new(0);
    let pool = FxPool::new(1, || {}).expect("thread starts");
    let mut tasks = [(); 2];
    alloc_count::start();
    let ran = pool.run(&mut tasks, |_| {
        ARRIVED.fetch_add(1, Ordering::SeqCst);
        while ARRIVED.load(Ordering::SeqCst) < 2 {
            std::thread::yield_now();
        }
        if is_fx_worker() {
            drop(std::hint::black_box(Box::new(0u64)));
        }
    });
    let calls = alloc_count::stop();
    assert!(ran);
    assert_eq!(calls, 2, "one Box and its free on the worker");
}
