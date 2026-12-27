//! Ratchet: every hardware control has a Modern UI binding, or is listed in
//! `tools/control-baseline.txt` (which may only shrink, `tools/check_controls.py`).
//!
//! The controls are the panel inventory, the menu items, the Synth OLED dial cells and the
//! gaps of `data/inventory_gaps.tsv`. A binding is a line of `data/modern_controls.tsv`: a
//! Modern UI source file and a text at the widget or command site. The test proves that the
//! text is in the non-test part of that file, not that the control behaves like the hardware.
//! Spec: `docs/specs/control-inventory.md` section 11.

use nord_panel::inventory::{all_controls, synth_dials::DIAL_CELLS};
use nord_panel::menus::all_pages;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MAP: &str = include_str!("../data/modern_controls.tsv");
const GAPS: &str = include_str!("../data/inventory_gaps.tsv");
const BASELINE: &str = include_str!("../../../tools/control-baseline.txt");

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
}

fn universe() -> BTreeSet<String> {
    let mut all: BTreeSet<String> = all_controls().into_iter().map(|c| c.id).collect();
    for page in all_pages() {
        all.extend(page.items.iter().map(|i| format!("menu:{}", i.id)));
    }
    all.extend(
        DIAL_CELLS
            .iter()
            .map(|c| format!("dial:{}:{}:{}", c.page, c.dial, c.label)),
    );
    all.extend(lines(GAPS).filter_map(|l| l.split('\t').next().map(str::to_string)));
    all
}

/// The source before its first test module.
fn non_test(source: &str) -> &str {
    source.split("#[cfg(test)]\nmod ").next().unwrap_or(source)
}

/// Errors of a binding table and baseline against the set of controls.
fn check(
    all: &BTreeSet<String>,
    map: &str,
    baseline: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut bound = BTreeMap::new();
    for line in lines(map) {
        let mut f = line.splitn(3, '\t');
        let (Some(id), Some(file), Some(needle)) = (f.next(), f.next(), f.next()) else {
            errors.push(format!("malformed binding line: {line:?}"));
            continue;
        };
        if bound.insert(id, ()).is_some() {
            errors.push(format!("{id}: two binding lines"));
        }
        match read(file) {
            None => errors.push(format!("{id}: no file modern_ui/{file}")),
            Some(src) if !non_test(&src).contains(needle) => errors.push(format!(
                "{id}: {needle:?} is no longer in modern_ui/{file}; fix the line if the \
                 control moved"
            )),
            Some(_) => {}
        }
    }
    let mut open = BTreeSet::new();
    for id in lines(baseline) {
        if !open.insert(id) {
            errors.push(format!("{id}: twice in the baseline"));
        }
        if bound.contains_key(id) {
            errors.push(format!("{id}: has a binding, remove it from the baseline"));
        }
    }
    for id in bound.keys().chain(open.iter()) {
        if !all.contains(*id) {
            errors.push(format!("{id}: not a control"));
        }
    }
    for id in all {
        if !bound.contains_key(id.as_str()) && !open.contains(id.as_str()) {
            errors.push(format!(
                "{id}: no Modern UI binding; add the widget and a line in \
                 crates/nord-gui/data/modern_controls.tsv"
            ));
        }
    }
    errors
}

#[test]
fn every_control_has_a_modern_ui_binding_or_is_baselined() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/modern_ui");
    let read = |file: &str| std::fs::read_to_string(root.join(file)).ok();
    let errors = check(&universe(), MAP, BASELINE, &read);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn the_check_rejects_unbound_stale_and_doubly_listed_controls() {
    let all: BTreeSet<String> = ["a", "b"].map(str::to_string).into();
    let read = |f: &str| (f == "x.rs").then(|| "knob A\n#[cfg(test)]\nmod t { knob B }".into());
    let errs = |map: &str, base: &str| check(&all, map, base, &read).join("\n");
    assert_eq!(errs("a\tx.rs\tknob A\n", "b\n"), "");
    assert!(errs("a\tx.rs\tknob A\n", "").contains("b: no Modern UI binding"));
    assert!(errs("a\tx.rs\tknob B\n", "b\n").contains("no longer in"));
    assert!(errs("a\ty.rs\tknob A\n", "b\n").contains("no file"));
    assert!(errs("a\tx.rs\tknob A\n", "a\nb\n").contains("has a binding"));
    assert!(errs("a\tx.rs\tknob A\n", "b\nz\n").contains("z: not a control"));
}
