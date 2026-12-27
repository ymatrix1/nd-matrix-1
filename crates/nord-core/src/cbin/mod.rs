//! Clavia Binary (`CBIN`) container, bitstream, preset and backup-manifest support.
//!
//! Spec: `docs/specs/cbin-and-presets.md`

mod atomic_file;
pub mod backup;
pub mod backup_presets;
pub mod backup_store;
pub mod backup_writer;
pub mod bitstream;
pub mod checksum;
pub mod container;
pub mod crc32;
pub mod fx_preset;
pub mod kb_zone;
pub mod layer_focus;
pub mod manifest;
pub mod organ_preset;
mod organ_vibrato_types;
pub mod piano_preset;
#[cfg(test)]
mod piano_preset_layout;
pub mod piano_sample;
pub mod presets;
pub mod program_file;
pub mod program_flags;
pub mod program_perf;
pub mod program_switches;
mod program_transpose;
pub mod sample;
pub mod sample_string_release;
pub mod sample_style;
pub mod sample_tail;
pub mod sample_unison;
pub mod section_preset;
pub mod sound_duplicates;
pub mod sound_folder;
pub mod sound_memory;
pub mod sound_report;
pub mod stored_archive;
pub mod synth_arp;
pub mod synth_osc;
pub mod synth_pattern;
pub mod synth_preset;
pub mod synth_raw;
pub mod synth_sustain;

pub use backup::*;
pub use backup_presets::*;
pub use backup_store::*;
pub use backup_writer::*;
pub use bitstream::*;
pub use checksum::CHECKSUM_START;
pub use container::*;
pub use manifest::*;
pub use piano_sample::*;
pub use presets::*;
pub use sample::*;
pub use sample_string_release::StringRelease;
pub use sample_style::{SampleEqCurve, SampleStyle};
pub use sample_tail::{apply_tail, tail_coefficients};
pub use sample_unison::SampleUnison;
pub use section_preset::SectionPreset;
pub use sound_duplicates::{duplicate_sets, program_fingerprint, sound_duplicates};
pub use sound_folder::{SoundFile, SoundFolder, SoundKind};
pub use sound_memory::{MemoryMeter, SoundMemory};
pub use stored_archive::stored_archive;
pub use synth_preset::*;
