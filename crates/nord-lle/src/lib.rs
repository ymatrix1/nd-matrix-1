//! Unified multi-chip LLE engine (bean `ns4-lle5`, spec `docs/specs/lle-engine.md`).
//!
//! * [`clock`]: the virtual-time scheduler (ARM timer ticks to DSP passes, integer exact).
//! * [`arm`]: the ARM0 side behind the [`arm::ArmHost`] trait (real [`arm::Arm0`] or a test fake).
//! * [`fx_effect`]: opt-in program effect (reverb) in the engine, default off (D455).
//! * [`fw_route`]: tone chip to FX routing from the images' DMA descriptors (D482), set by the
//!   caller; `lle_engine_run` sets it by default (D1751).
//! * [`tick_budget`]: the ARM instruction budget of a 24 kHz tick, derived from the firmware clocks.
//! * [`route`]: ARM message to chip/core routing.
//! * [`smp_refill`]: SMP `.npno` page refill (descriptor detection, flash placement).
//! * [`input`]: neutral live events to ARM0 input traffic (`nord_core::lle_io`).
//! * [`panel_seq`], [`panel_keys`]: encoder turns and buttons on the panel key matrix.
//! * [`panel_analog`]: knobs and the mod wheel as converter samples.
//! * [`display`]: opt-in mirror of the two OLED frame buffers.
//! * [`program_store`]: a program of the user's `.ns4b` in the ARM0 program store.
//! * [`keybed`]: opt-in serial pacing of the MIDI bytes (`InputMode`, audit row A02).
//! * [`engine`]: [`engine::LleEngine`] composing all of it with the audio bus.
//! * [`block`]: the output as blocks at the host rate ([`resample`]).
//! * [`golden`]: the golden render harness (per-chip digests, tier and bus equivalence).
//! * [`load`]: images from a user-provided directory at run time.
//! * [`tiers`], [`arm_tier`], [`node`], [`tier_chips`], [`telemetry`], `engine_tiers`: the fast
//!   ARM and SHARC tiers behind [`tiers::EngineTiers`] (default: today's behaviour) and their timing.
//!
//! No vendor bytes live in this crate (D20, D128); images are read at run time.

pub mod arm;
mod arm_faults;
pub mod arm_tier;
pub mod arm_wwatch;
pub mod block;
pub mod boot_pools;
pub mod boot_ports;
pub mod clock;
pub mod core_alias;
pub mod digest_parts;
pub mod display;
pub mod engine;
mod engine_smp;
mod engine_tiers;
pub mod fake_arm;
pub mod ffs_image;
pub mod fw_route;
#[cfg(test)]
mod fw_values_dsp_tests;
pub mod fx_effect;
pub mod fx_fir;
pub mod fx_install_at;
pub mod fx_unit_edit;
pub mod golden;
pub mod input;
pub mod irq_delay;
pub mod keybed;
pub mod library_flash;
pub mod live_return;
pub mod load;
pub mod node;
pub mod panel_analog;
pub mod panel_keys;
pub mod panel_seq;
pub mod pedal_settle;
pub mod piano_bind_at;
pub mod piano_redeliver;
pub mod program_store;
pub mod pru;
pub mod resample;
pub mod return_feed;
pub mod rotary_loop;
pub mod route;
pub mod sample_bind;
pub mod sample_bind_at;
pub mod sample_pcm;
pub mod sample_resolve;
pub mod sample_sty;
pub mod scheduled;
pub mod smp_refill;
pub mod sound_bind;
pub mod strip_tx;
pub mod sy_flash;
pub mod sy_frames;
pub mod sy_library;
pub mod sy_pitch;
pub mod sy_voice_free;
pub mod telemetry;
pub mod tick_budget;
pub mod tier_chips;
pub mod tiers;

#[cfg(test)]
mod engine_core_tests;
#[cfg(test)]
mod engine_tests;
#[cfg(test)]
mod tier_arm_tests;
#[cfg(test)]
mod tier_cross_tests;
#[cfg(test)]
mod tier_discover_tests;
pub mod tier_fixtures;
#[cfg(test)]
mod tier_lockstep_tests;
#[cfg(test)]
mod tier_tests;
