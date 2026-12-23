//! Gets the [`AudioCallback`] (and with it the engine) back from a stream that is being replaced,
//! so a new device buffer size does not reset the loaded program or any other engine state.
//!
//! The stream's closure owns a [`Holder`]. [`Link::reclaim`] raises an atomic flag; the next
//! callback moves the box into a preallocated one-slot channel and writes silence from then on. A
//! stream that no longer calls back hands the box over when the closure is dropped. The flag is
//! needed besides the drop: cpal 0.15.3 on CoreAudio never drops the closure of a non-default
//! device (its disconnect listener holds the stream), and a leaked stream stays parked and silent.
//! On the audio thread this is one atomic load per block and, once, a pointer move: no allocation,
//! no lock (the control side polls with `try_recv`, so there is no sleeping receiver to wake).

use super::callback::AudioCallback;
use crossbeam_channel::{bounded, Receiver, Sender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long [`Link::reclaim`] waits for a running stream to reach its next block.
///
/// ASSUMED: 500 ms is over ten times the longest offered buffer (2048 frames at 44.1 kHz is
/// 46 ms). A stream that does not answer is dead and is dropped instead.
pub const RECLAIM_TIMEOUT: Duration = Duration::from_millis(500);

/// The control thread's end: one per stream.
pub struct Link {
    park: Arc<AtomicBool>,
    home: Receiver<Box<AudioCallback>>,
}

/// The audio closure's end.
pub struct Holder {
    park: Arc<AtomicBool>,
    home: Sender<Box<AudioCallback>>,
    callback: Option<Box<AudioCallback>>,
}

/// A link and a source of holders for one stream. A second holder is only made after the first
/// was dropped (the driver refused the stream and it is built again).
pub struct Handoff {
    park: Arc<AtomicBool>,
    tx: Sender<Box<AudioCallback>>,
    rx: Receiver<Box<AudioCallback>>,
}

impl Handoff {
    pub fn new() -> Self {
        let (tx, rx) = bounded(1);
        Self {
            park: Arc::new(AtomicBool::new(false)),
            tx,
            rx,
        }
    }

    pub fn holder(&self, callback: Box<AudioCallback>) -> Holder {
        Holder {
            park: Arc::clone(&self.park),
            home: self.tx.clone(),
            callback: Some(callback),
        }
    }

    /// The callback of a holder that was already dropped (a stream that failed to build).
    pub fn returned(&self) -> Option<Box<AudioCallback>> {
        self.rx.try_recv().ok()
    }

    pub fn link(self) -> Link {
        Link {
            park: self.park,
            home: self.rx,
        }
    }
}

impl Default for Handoff {
    fn default() -> Self {
        Self::new()
    }
}

impl Link {
    /// Asks a running stream for its callback and waits up to `timeout`. `None` leaves the flag
    /// raised: drop the stream, then call [`Link::returned`].
    pub fn reclaim(&self, timeout: Duration) -> Option<Box<AudioCallback>> {
        self.park.store(true, Ordering::Release);
        let start = Instant::now();
        loop {
            if let Ok(cb) = self.home.try_recv() {
                return Some(cb);
            }
            if start.elapsed() >= timeout {
                return None;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The callback, if dropping the stream handed it over.
    pub fn returned(&self) -> Option<Box<AudioCallback>> {
        self.home.try_recv().ok()
    }
}

impl Holder {
    /// The body of the stream callback. Writes silence once the callback has been asked back.
    pub fn run<S: Default + Copy>(&mut self, data: &mut [S], write: fn(usize, f32, f32, &mut [S])) {
        if self.park.load(Ordering::Acquire) {
            self.send_home();
        }
        match &mut self.callback {
            Some(cb) => cb.run(data, write),
            None => data.fill(S::default()),
        }
    }

    fn send_home(&mut self) {
        if let Some(cb) = self.callback.take() {
            // The slot holds one box and this holder is its only live sender, so this cannot
            // fail; never free the engine here if it somehow does.
            if let Err(e) = self.home.try_send(cb) {
                std::mem::forget(e.into_inner());
            }
        }
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        self.send_home();
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::render_frame_to_f32;
    use super::super::{standalone_engine, AudioCommand, AudioMeter};
    use super::*;

    fn callback() -> (Box<AudioCallback>, Sender<AudioCommand>) {
        let (tx, rx) = bounded(16);
        let meter = Arc::new(AudioMeter::default());
        let cb = AudioCallback::new(standalone_engine(48_000.0), rx, 2, meter);
        (Box::new(cb), tx)
    }

    #[test]
    fn a_running_stream_hands_back_the_same_engine_and_goes_silent() {
        let (mut cb, tx) = callback();
        cb.engine_mut().layer_levels[0].base = 0.123;
        let handoff = Handoff::new();
        let mut holder = handoff.holder(cb);
        let link = handoff.link();
        let audio = std::thread::spawn(move || {
            let mut data = [1.0f32; 64];
            loop {
                holder.run(&mut data, render_frame_to_f32);
                if holder.callback.is_none() {
                    return data;
                }
                std::thread::yield_now();
            }
        });
        let mut back = link.reclaim(Duration::from_secs(5)).expect("handed back");
        assert_eq!(audio.join().unwrap(), [0.0f32; 64]);
        assert_eq!(back.engine_mut().layer_levels[0].base, 0.123);
        // Commands sent while no stream runs are still queued for the next one.
        tx.send(AudioCommand::SetMasterVolume(0.5)).unwrap();
        let mut data = [0.0f32; 64];
        back.run(&mut data, render_frame_to_f32);
        assert!(tx.is_empty());
    }

    #[test]
    fn a_stalled_stream_hands_back_when_it_is_dropped() {
        let handoff = Handoff::new();
        let holder = handoff.holder(callback().0);
        let link = handoff.link();
        assert!(link.reclaim(Duration::from_millis(2)).is_none());
        drop(holder);
        assert!(link.returned().is_some());
        assert!(link.returned().is_none());
    }

    #[test]
    fn a_stream_that_failed_to_build_returns_the_callback_for_the_retry() {
        let handoff = Handoff::new();
        drop(handoff.holder(callback().0));
        let again = handoff.returned().expect("returned by the drop");
        let mut holder = handoff.holder(again);
        holder.run(&mut [0.0f32; 32], render_frame_to_f32);
        assert!(holder.callback.is_some());
    }
}
