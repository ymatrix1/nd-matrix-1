//! The program / piano / sample names of the opened backup library as the panel sees them, and
//! the load requests the panel hands back to the app (the panel never touches the archive).

use std::path::Path;

/// What the panel asks the library to load. Drained by `BackupLibraryState::sync_program_panel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadRequest {
    /// A `.ns4p` entry.
    Program(String),
    /// A `.npno` entry into Piano A (`slot_b = false`) or B.
    Piano { entry: String, slot_b: bool },
    /// A `.nsmp4` entry into Synth layer `0..3`. A normal load brings the sample's own preset
    /// (manual p.29); `keep_edits` (Waveform held while turning the dial) swaps the audio only.
    Sample {
        entry: String,
        layer: usize,
        keep_edits: bool,
    },
    /// A Preset Library entry (archive path, or the virtual path of a stored preset) into its
    /// section, or into the layer `single`.
    Preset {
        section: nord_core::cbin::PresetSection,
        entry: String,
        single: Option<nord_core::morph::LayerId>,
    },
}

/// Names of the opened `.ns4b` backup (empty while none is open).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub programs: Vec<String>,
    pub pianos: Vec<String>,
    pub samples: Vec<String>,
}

/// File stem of an archive entry: `Program/Bank A/Sweet Layers.ns4p` -> `Sweet Layers`.
pub fn display_name(entry: &str) -> String {
    Path::new(entry)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(entry)
        .to_string()
}

impl Catalog {
    /// Replaces the lists; returns `true` when anything changed.
    pub fn set(&mut self, programs: &[String], pianos: &[String], samples: &[String]) -> bool {
        let new = Catalog {
            programs: programs.to_vec(),
            pianos: pianos.to_vec(),
            samples: samples.to_vec(),
        };
        let changed = *self != new;
        if changed {
            *self = new;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_reports_changes_only() {
        let mut c = Catalog::default();
        let p = vec!["a.ns4p".to_string()];
        assert!(c.set(&p, &[], &[]));
        assert!(!c.set(&p, &[], &[]));
        assert!(c.set(&p, &["x.npno".into()], &[]));
    }
}
