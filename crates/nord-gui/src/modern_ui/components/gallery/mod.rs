//! The component gallery: every component in every state, rendered headless.
//!
//! Each state has a geometry check (nothing paints outside the component) and the component has a
//! text snapshot of what it paints (`snapshots/<name>.txt`): shape kind, rectangle to half a point,
//! colours and text. The snapshot is text, not an image, so it needs no GPU in CI. After an
//! intended change run `UPDATE_SNAPSHOTS=1 cargo test -p nord-gui gallery` and read the diff.

mod entries;
mod more;
mod snapshot;

use entries::{entries, Entry};
use snapshot::{describe, painted};

/// How far a shape may paint outside its component (drop shadows and anti-aliasing).
const BLEED: f32 = 2.0;

#[test]
fn every_state_paints_inside_its_component() {
    for Entry { component, states } in entries() {
        for (state, draw) in states {
            let (rect, shapes) = painted(&draw);
            assert!(rect.is_positive(), "{component} {state}: empty");
            assert!(!shapes.is_empty(), "{component} {state}: paints nothing");
            for s in &shapes {
                let b = s.visual_bounding_rect();
                assert!(
                    !b.is_positive() || rect.expand(BLEED).contains_rect(b),
                    "{component} {state}: {b:?} leaves {rect:?}"
                );
            }
        }
    }
}

#[test]
fn every_component_matches_its_snapshot() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/modern_ui/components/gallery/snapshots");
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut failed = Vec::new();
    for Entry { component, states } in entries() {
        let mut text = String::new();
        for (state, draw) in states {
            let (rect, shapes) = painted(&draw);
            text.push_str(&describe(state, rect, &shapes));
        }
        let path = dir.join(format!("{component}.txt"));
        if update {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &text).unwrap();
        } else {
            // Git may check the snapshot out with CRLF line ends.
            let want = std::fs::read_to_string(&path)
                .unwrap_or_default()
                .replace("\r\n", "\n");
            if want != text {
                failed.push(component);
            }
        }
    }
    assert!(
        failed.is_empty(),
        "changed: {failed:?} (UPDATE_SNAPSHOTS=1 to accept)"
    );
}

#[test]
fn on_and_off_states_look_different() {
    for Entry { component, states } in entries() {
        let pictures: Vec<String> = states
            .iter()
            .map(|(_, draw)| {
                let (rect, shapes) = painted(draw);
                describe("", rect, &shapes)
            })
            .collect();
        for (i, a) in pictures.iter().enumerate() {
            assert!(
                !pictures[i + 1..].contains(a),
                "{component}: {} looks like a later state",
                states[i].0
            );
        }
    }
}
