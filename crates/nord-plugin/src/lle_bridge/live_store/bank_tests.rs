//! Synthetic template, programs and backups only.

use super::*;
use crate::lle_bridge::live::BlockEngine;
use nord_core::cbin::crc32::crc32;
use nord_core::cbin::{stored_archive, CbinFile, CbinHeader, CbinKind};
use nord_core::lle_io::{LleEvent, LleInput, LleTelemetry, TelemetrySnapshot};
use nord_lle::program_store;

/// A `.ns4p` whose body is `fill`, at `(bank, location)`.
fn program(fill: u8, bank: u16, location: u16) -> Vec<u8> {
    let mut f = CbinFile {
        header: CbinHeader {
            format_version: 1,
            kind: CbinKind::Program,
            bank_index: bank,
            location_index: location,
            category_id: 7,
            schema_id: 0x0139,
            schema_le: 0x0139,
            checksum: 0,
            reserved: [0; 18],
        },
        payload: vec![fill; 820],
    };
    f.refresh_checksum();
    f.to_bytes()
}

/// A one-program store in the layout `nord_lle::program_store` reads: seven 128-byte clusters
/// from 0x40, each `01 00 <index> 00` plus 124 bytes of `size, crc, name, p4sn, .., body`.
fn template() -> Vec<u8> {
    let body = [0x5A; 824];
    let mut stream = vec![0; 868];
    stream[..4].copy_from_slice(&860u32.to_le_bytes());
    stream[4..8].copy_from_slice(&crc32(&body).to_le_bytes());
    stream[32..36].copy_from_slice(b"p4sn");
    stream[44..].copy_from_slice(&body);
    let mut image = vec![0xFF; program_store::IMAGE_BYTES];
    image[..4].copy_from_slice(&0x99F8_B879u32.to_le_bytes());
    for (index, chunk) in stream.chunks(124).enumerate() {
        let at = 0x40 + index * 0x80;
        image[at..at + 4].copy_from_slice(&[1, 0, index as u8, 0]);
        image[at + 4..at + 4 + chunk.len()].copy_from_slice(chunk);
    }
    image
}

fn backup(test: &str, entries: &[(&str, &[u8])]) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "nord-live-store-{test}-{}.ns4b",
        std::process::id()
    ));
    std::fs::write(&path, stored_archive(entries).unwrap()).unwrap();
    path
}

#[test]
fn the_store_holds_the_wanted_bank_with_each_program_at_its_location() {
    let (other, first, third) = (program(1, 0, 0), program(2, 1, 0), program(3, 1, 2));
    let path = backup(
        "bank",
        &[
            ("Program/Bank A/Other.ns4p", &other),
            ("Program/Bank B/First.ns4p", &first),
            ("Program/Bank B/Third.ns4p", &third),
        ],
    );
    let source = StoreSource {
        library: path.clone(),
        location: 64 + 2,
    };
    let store = bank_store(&template(), &source);
    let missing = bank_store(
        &template(),
        &StoreSource {
            location: 64 + 1,
            ..source
        },
    );
    std::fs::remove_file(&path).unwrap();
    let store = store.unwrap();
    assert_eq!(store.slot, 2);
    let want = program_store::with_programs(
        &template(),
        &[
            ("First", first.as_slice()),
            (MISSING_NAME, third.as_slice()),
            ("Third", third.as_slice()),
        ],
    );
    assert!(store.image == want.unwrap(), "records differ");
    let error = missing.err().expect("the wanted program is not there");
    assert!(error.contains("no program at bank 1 location 1"), "{error}");
}

#[test]
fn an_unusable_program_leaves_its_slot_and_an_unusable_template_fails() {
    let (good, mut bad) = (program(1, 0, 1), program(2, 0, 0));
    bad[100] ^= 1; // the file checksum no longer matches
    let path = backup(
        "bad",
        &[
            ("Program/Bank A/Bad.ns4p", &bad),
            ("Program/Bank A/Good.ns4p", &good),
        ],
    );
    let at = |location| StoreSource {
        library: path.clone(),
        location,
    };
    let store = bank_store(&template(), &at(1));
    let wanted_bad = bank_store(&template(), &at(0));
    let no_template = bank_store(&[0; 16], &at(1));
    std::fs::remove_file(&path).unwrap();
    let want = program_store::with_programs(
        &template(),
        &[(MISSING_NAME, good.as_slice()), ("Good", good.as_slice())],
    );
    assert!(store.unwrap().image == want.unwrap(), "records differ");
    assert!(wanted_bad.is_err());
    assert!(no_template.is_err());
    assert!(bank_store(&template(), &at(1)).is_err(), "library gone");
}

/// Counts frames and notes when each event came.
#[derive(Default)]
struct Probe {
    frames: u64,
    events: Vec<(u64, LleEvent)>,
    fault: Option<String>,
}

impl LleInput for Probe {
    fn handle_event(&mut self, event: LleEvent) {
        self.events.push((self.frames, event));
    }
}

impl LleTelemetry for Probe {
    fn fill_telemetry(&self, _out: &mut TelemetrySnapshot) {}
}

impl BlockEngine for Probe {
    fn render_block(&mut self, left: &mut [f32], _right: &mut [f32]) -> usize {
        self.frames += left.len() as u64;
        left.len()
    }

    fn fault(&self) -> Option<&str> {
        self.fault.as_deref()
    }
}

#[test]
fn recall_waits_for_the_boot_then_sends_one_program_change() {
    let mut p = Probe::default();
    recall(&mut p, 48_000, 0).unwrap();
    assert!(p.frames == 0 && p.events.is_empty(), "slot 0 is the boot");
    recall(&mut p, 48_000, 9).unwrap();
    let change = LleEvent::ProgramChange {
        channel: 0,
        program: 9,
    };
    // 6000 and 1500 ticks at 24 kHz, in 48 kHz frames
    assert_eq!(p.events, [(12_000, change)]);
    assert_eq!(p.frames, 15_000);
    p.fault = Some("stopped".into());
    assert_eq!(recall(&mut p, 48_000, 1), Err("stopped".into()));
}
