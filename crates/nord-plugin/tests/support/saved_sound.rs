//! Shared inputs of the host state tests: parameter values and a loaded program as the plugin
//! saves it.

use nih_plug::prelude::*;
use nord_core::cbin::{CbinFile, OrganPresetDecoded, ProgramDecoded, SectionPreset};
use nord_plugin::loader::LoadJob;
use nord_plugin::NdMatrix1Plugin;

/// A normalized value in `0..=1` that depends on the parameter's index and is at least 0.4 away
/// from `current`, so discrete parameters change too.
pub fn spread(index: usize, current: f64) -> f64 {
    let v = (index as f64 * 0.618_034).fract() * 0.1;
    if current < 0.5 {
        0.9 + v
    } else {
        v
    }
}

struct Init;
impl InitContext<NdMatrix1Plugin> for Init {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Vst3
    }
    fn execute(&self, _task: ()) {}
    fn set_latency_samples(&self, _samples: u32) {}
    fn set_current_voice_capacity(&self, _capacity: u32) {}
}

struct Ctx(Transport);
impl ProcessContext<NdMatrix1Plugin> for Ctx {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Vst3
    }
    fn execute_background(&self, _task: ()) {}
    fn execute_gui(&self, _task: ()) {}
    fn transport(&self) -> &Transport {
        &self.0
    }
    fn next_event(&mut self) -> Option<NoteEvent<()>> {
        None
    }
    fn send_event(&mut self, _event: NoteEvent<()>) {}
    fn set_latency_samples(&self, _samples: u32) {}
    fn set_current_voice_capacity(&self, _capacity: u32) {}
}

/// The `library-state` field after loading a program and an Organ preset the way the editor
/// does.
pub fn loaded_sound() -> String {
    let mut plugin = NdMatrix1Plugin::default();
    plugin.library_source = nord_plugin::auto_library::LibrarySource::None;
    let config = BufferConfig {
        sample_rate: 48_000.0,
        min_buffer_size: None,
        max_buffer_size: 256,
        process_mode: ProcessMode::Realtime,
    };
    assert!(plugin.initialize(&NdMatrix1Plugin::AUDIO_IO_LAYOUTS[0], &config, &mut Init));

    let mut program = ProgramDecoded::default();
    program.organ.layer_a_enabled = true;
    program.organ.drawbars_a = [1, 2, 3, 4, 5, 6, 7, 8, 0];
    let bytes = program.to_cbin_file(0, 0).unwrap().to_bytes();
    let mut program = CbinFile::parse(&bytes).unwrap().decode_program().unwrap();
    program.name = "Mine".into();
    let mut organ = OrganPresetDecoded::default();
    organ.drawbars_a = [0, 0, 8, 8, 0, 0, 3, 0, 0];

    // SAFETY: `Transport` is plain data; all-zero is a valid value.
    let mut ctx = Ctx(unsafe { std::mem::zeroed() });
    ctx.0.sample_rate = 48_000.0;
    let (mut l, mut r) = (vec![0.0f32; 256], vec![0.0f32; 256]);
    for job in [
        LoadJob::Program(Box::new(program)),
        LoadJob::Preset {
            preset: Box::new(SectionPreset::Organ(Box::new(organ))),
            single: None,
        },
    ] {
        plugin.load_tx.push(job).unwrap();
        let mut buffer = Buffer::default();
        // SAFETY: the slices outlive `buffer` and are exactly 256 frames long.
        unsafe { buffer.set_slices(256, |o| *o = vec![&mut l[..], &mut r[..]]) };
        let mut aux = AuxiliaryBuffers {
            inputs: &mut [],
            outputs: &mut [],
        };
        plugin.process(&mut buffer, &mut aux, &mut ctx);
    }
    let field = plugin.params.serialize_fields()["library-state"].clone();
    assert!(field.contains("Mine"), "{field}");
    field
}
