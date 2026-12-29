//! Header of the Piano model list: type name, the number of models of the type and the index
//! of the current one (manual p.25 LIST view), e.g. `Grand 2/8`.

use crate::library::BackupLibraryState;
use nord_core::piano::PianoCategory;

/// `current` is the sound name on the focused layer; `picked` the type chosen in the category
/// column. A picked type other than the current model's shows its count only. `None` when there
/// is neither a picked type nor a model of the library to name.
pub(super) fn header(
    library: &BackupLibraryState,
    current: Option<&str>,
    picked: Option<&str>,
) -> Option<String> {
    let at = current
        .and_then(|name| library.piano_entry_of(name))
        .and_then(|entry| library.pianos.iter().position(|e| e == entry));
    let own = at.and_then(|i| library.piano_types.get(i).copied());
    let cat = picked
        .and_then(|p| PianoCategory::ALL.into_iter().find(|c| c.label() == p))
        .or(own)?;
    let count = library.piano_types.iter().filter(|&&t| t == cat).count();
    let name = cat.label().to_uppercase();
    Some(match at.filter(|_| own == Some(cat)) {
        Some(i) => {
            let index = library.piano_types[..=i].iter().filter(|&&t| t == cat);
            format!("{name} {}/{count}", index.count())
        }
        None => format!("{name} ({count})"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::piano::NpnoSound;
    use std::sync::Arc;

    fn library() -> BackupLibraryState {
        let mut lib = BackupLibraryState::new();
        lib.pianos = ["a", "b", "c"]
            .map(|n| format!("Piano/x/{n}.npno"))
            .to_vec();
        use PianoCategory::{Grand, Upright};
        lib.piano_types = vec![Grand, Grand, Upright];
        lib.cache_piano_for_test(
            "Piano/x/b.npno",
            Arc::new(NpnoSound::new_synthetic("B#x  Lrg", 60, &[0.1], 48_000.0)),
        );
        lib
    }

    #[test]
    fn the_header_counts_the_type_and_places_the_current_model() {
        let lib = library();
        let head = |current, picked| header(&lib, current, picked);
        assert_eq!(head(Some("B#x  Lrg"), None).as_deref(), Some("GRAND 2/2"));
        assert_eq!(
            head(Some("B#x  Lrg"), Some("Grand")).as_deref(),
            Some("GRAND 2/2")
        );
        assert_eq!(
            head(Some("B#x  Lrg"), Some("Upright")).as_deref(),
            Some("UPRIGHT (1)")
        );
        assert_eq!(head(None, None), None);
        assert_eq!(head(Some("unknown"), None), None);
    }
}
