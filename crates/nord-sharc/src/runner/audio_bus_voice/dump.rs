//! Diagnostic dump of the raw voice records a [`super::VoiceTap`] mixes (`NS4_VOICE_DUMP=PREFIX`).
//!
//! The tap's own output is decimated and summed over the channels; a stage comparison needs the four
//! stage-rate samples of one channel. Each tap writes `PREFIX.<n>` (`n` = creation order in the
//! process), one little-endian record per moved channel per pass: `u32` channel, then the eight
//! record words. Used by `tools/synth_voice_compare.py`. Off unless the variable is set.

use std::fs::File;
use std::io::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Open dump file of one tap.
#[derive(Clone, Debug)]
pub(super) struct Dump(Arc<File>);

impl Dump {
    /// The dump of the next tap, or `None` without the variable or if the file cannot be made.
    pub(super) fn from_env() -> Option<Self> {
        let prefix = std::env::var("NS4_VOICE_DUMP")
            .ok()
            .filter(|p| !p.is_empty())?;
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self::create(&format!("{prefix}.{n}"))
    }

    fn create(path: &str) -> Option<Self> {
        match File::create(path) {
            Ok(f) => Some(Self(Arc::new(f))),
            Err(e) => {
                eprintln!("NS4_VOICE_DUMP: {path}: {e}");
                None
            }
        }
    }

    /// Appends one record; a write error drops the record (diagnostic only).
    pub(super) fn record(&self, channel: usize, words: &[u32]) {
        let mut b = Vec::with_capacity(4 + 4 * words.len());
        b.extend_from_slice(&(channel as u32).to_le_bytes());
        for w in words {
            b.extend_from_slice(&w.to_le_bytes());
        }
        let _ = (&*self.0).write_all(&b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_the_channel_then_the_words_little_endian() {
        let path = std::env::temp_dir().join(format!("ns4-voice-dump-{}", std::process::id()));
        let d = Dump::create(path.to_str().unwrap()).unwrap();
        d.record(3, &[1, 0x0102_0304]);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            [3, 0, 0, 0, 1, 0, 0, 0, 4, 3, 2, 1]
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_path_that_cannot_be_made_gives_no_dump() {
        assert!(Dump::create("/nonexistent-dir/x").is_none());
    }
}
