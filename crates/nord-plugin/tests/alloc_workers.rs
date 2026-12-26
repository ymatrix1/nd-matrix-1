//! The counting allocator sees the FX pool workers (TD-38). Its own test binary: a worker's
//! allocation counts in every open window of the process, so it must not run beside other tests.

#[path = "support/alloc_count.rs"]
mod alloc_count;

use nord_core::fx_pool::{is_fx_worker, FxPool};
use std::sync::Barrier;

#[test]
fn an_allocation_on_an_fx_worker_is_counted() {
    // Both tasks wait for each other, so one of them runs on a worker.
    static MEET: Barrier = Barrier::new(2);
    let pool = FxPool::new(1, || {}).expect("thread starts");
    let mut tasks = [(); 2];
    alloc_count::start();
    let ran = pool.run(&mut tasks, |_| {
        MEET.wait();
        if is_fx_worker() {
            drop(std::hint::black_box(Box::new(0u64)));
        }
    });
    let calls = alloc_count::stop();
    assert!(ran);
    assert_eq!(calls, 2, "one Box and its free on the worker");
}
