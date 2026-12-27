//! A minimal CLAP host over the C ABI: the factory, one instance, parameters, state streams and
//! processing with parameter events. Each test binary uses the part it needs.
#![allow(dead_code)]

use std::ffi::{c_char, c_void, CStr};
use std::ptr::{null, null_mut};

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::{
    clap_event_header, clap_event_param_value, clap_input_events, clap_output_events,
    CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_PARAM_VALUE,
};
use clap_sys::ext::params::{clap_param_info, clap_plugin_params, CLAP_EXT_PARAMS};
use clap_sys::ext::state::{clap_plugin_state, CLAP_EXT_STATE};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::{clap_process, CLAP_PROCESS_ERROR};
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;

// Links the plugin library, which exports the entry point below.
use nord_plugin as _;

extern "C" {
    #[allow(non_upper_case_globals)]
    static clap_entry: clap_plugin_entry;
}

const BLOCK: usize = 512;

unsafe extern "C" fn no_extension(_: *const clap_host, _: *const c_char) -> *const c_void {
    null()
}
unsafe extern "C" fn ignore(_: *const clap_host) {}

static HOST: clap_host = clap_host {
    clap_version: CLAP_VERSION,
    host_data: null_mut(),
    name: c"test host".as_ptr(),
    vendor: c"test".as_ptr(),
    url: c"".as_ptr(),
    version: c"1".as_ptr(),
    get_extension: Some(no_extension),
    request_restart: Some(ignore),
    request_process: Some(ignore),
    request_callback: Some(ignore),
};

pub struct Instance {
    pub plugin: *const clap_plugin,
    active: bool,
}

/// One parameter as the host lists it.
pub struct Param {
    pub id: u32,
    pub name: String,
    pub flags: u32,
    pub min: f64,
    pub max: f64,
}

impl Instance {
    pub fn new() -> Self {
        // SAFETY: host call order: entry init, factory, create, init. The entry's init may be
        // called again for every instance.
        unsafe {
            assert!(clap_entry.init.unwrap()(c"".as_ptr()));
            let factory = clap_entry.get_factory.unwrap()(CLAP_PLUGIN_FACTORY_ID.as_ptr())
                .cast::<clap_plugin_factory>();
            let desc = (*factory).get_plugin_descriptor.unwrap()(factory, 0);
            let plugin = (*factory).create_plugin.unwrap()(factory, &HOST, (*desc).id);
            assert!(!plugin.is_null());
            assert!((*plugin).init.unwrap()(plugin));
            Self {
                plugin,
                active: false,
            }
        }
    }

    pub fn extension<T>(&self, id: &CStr) -> &T {
        // SAFETY: an extension pointer lives as long as the plugin.
        unsafe {
            let ext = (*self.plugin).get_extension.unwrap()(self.plugin, id.as_ptr());
            ext.cast::<T>().as_ref().expect("extension")
        }
    }

    /// Every parameter a host can write.
    pub fn parameters(&self) -> Vec<Param> {
        let ext: &clap_plugin_params = self.extension(CLAP_EXT_PARAMS);
        // SAFETY: `info` is a plain out parameter; the name is NUL terminated.
        unsafe {
            (0..ext.count.unwrap()(self.plugin))
                .map(|i| {
                    let mut info: clap_param_info = std::mem::zeroed();
                    assert!(ext.get_info.unwrap()(self.plugin, i, &mut info));
                    Param {
                        id: info.id,
                        name: CStr::from_ptr(info.name.as_ptr())
                            .to_string_lossy()
                            .into_owned(),
                        flags: info.flags,
                        min: info.min_value,
                        max: info.max_value,
                    }
                })
                .collect()
        }
    }

    pub fn value(&self, id: u32) -> f64 {
        let ext: &clap_plugin_params = self.extension(CLAP_EXT_PARAMS);
        let mut v = f64::NAN;
        // SAFETY: plain query.
        assert!(unsafe { ext.get_value.unwrap()(self.plugin, id, &mut v) });
        v
    }

    /// Parameter edits outside processing (`clap_plugin_params.flush`).
    pub fn flush(&self, values: &[(u32, f64)]) {
        let ext: &clap_plugin_params = self.extension(CLAP_EXT_PARAMS);
        let events = events(values);
        let (input, output) = (input_events(&events), output_events());
        // SAFETY: the event lists outlive the call.
        unsafe { ext.flush.unwrap()(self.plugin, &input, &output) };
    }

    pub fn save(&self) -> Vec<u8> {
        unsafe extern "C" fn write(s: *const clap_ostream, buf: *const c_void, n: u64) -> i64 {
            let out = &mut *(*s).ctx.cast::<Vec<u8>>();
            out.extend_from_slice(std::slice::from_raw_parts(buf.cast(), n as usize));
            n as i64
        }
        let mut bytes = Vec::<u8>::new();
        let stream = clap_ostream {
            ctx: (&mut bytes as *mut Vec<u8>).cast(),
            write: Some(write),
        };
        let ext: &clap_plugin_state = self.extension(CLAP_EXT_STATE);
        // SAFETY: the stream outlives the call.
        assert!(unsafe { ext.save.unwrap()(self.plugin, &stream) });
        bytes
    }

    pub fn load(&self, bytes: &[u8]) {
        unsafe extern "C" fn read(s: *const clap_istream, buf: *mut c_void, n: u64) -> i64 {
            let rest = &mut *(*s).ctx.cast::<&[u8]>();
            let take = rest.len().min(n as usize);
            std::ptr::copy_nonoverlapping(rest.as_ptr(), buf.cast(), take);
            *rest = &rest[take..];
            take as i64
        }
        let mut rest: &[u8] = bytes;
        let stream = clap_istream {
            ctx: (&mut rest as *mut &[u8]).cast(),
            read: Some(read),
        };
        let ext: &clap_plugin_state = self.extension(CLAP_EXT_STATE);
        // SAFETY: the stream outlives the call.
        assert!(unsafe { ext.load.unwrap()(self.plugin, &stream) });
    }

    pub fn activate(&mut self) {
        // SAFETY: host call order: activate, start processing.
        unsafe {
            assert!((*self.plugin).activate.unwrap()(
                self.plugin,
                48_000.0,
                1,
                BLOCK as u32
            ));
            assert!((*self.plugin).start_processing.unwrap()(self.plugin));
        }
        self.active = true;
    }

    /// One block with main and aux stereo outputs and `automation` at frame 0.
    pub fn process(&self, automation: &[(u32, f64)]) {
        let mut audio = [[0.0f32; BLOCK]; 4];
        let mut channels: Vec<*mut f32> = audio.iter_mut().map(|c| c.as_mut_ptr()).collect();
        let (main, aux) = channels.split_at_mut(2);
        let bus = |c: &mut [*mut f32]| clap_audio_buffer {
            data32: c.as_mut_ptr() as _,
            data64: null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let mut outputs = [bus(main), bus(aux)];
        let events = events(automation);
        let (input, output) = (input_events(&events), output_events());
        let process = clap_process {
            steady_time: -1,
            frames_count: BLOCK as u32,
            transport: null(),
            audio_inputs: null(),
            audio_outputs: outputs.as_mut_ptr(),
            audio_inputs_count: 0,
            audio_outputs_count: 2,
            in_events: &input,
            out_events: &output,
        };
        // SAFETY: all buffers and lists outlive the call.
        let status = unsafe { (*self.plugin).process.unwrap()(self.plugin, &process) };
        assert_ne!(status, CLAP_PROCESS_ERROR);
        assert!(audio.iter().flatten().all(|v| v.is_finite()));
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: reverse of the call order in `new` / `activate`.
        unsafe {
            if self.active {
                (*self.plugin).stop_processing.unwrap()(self.plugin);
                (*self.plugin).deactivate.unwrap()(self.plugin);
            }
            (*self.plugin).destroy.unwrap()(self.plugin);
        }
    }
}

fn events(values: &[(u32, f64)]) -> Vec<clap_event_param_value> {
    values
        .iter()
        .map(|&(param_id, value)| clap_event_param_value {
            header: clap_event_header {
                size: std::mem::size_of::<clap_event_param_value>() as u32,
                time: 0,
                space_id: CLAP_CORE_EVENT_SPACE_ID,
                type_: CLAP_EVENT_PARAM_VALUE,
                flags: 0,
            },
            param_id,
            cookie: null_mut(),
            note_id: -1,
            port_index: -1,
            channel: -1,
            key: -1,
            value,
        })
        .collect()
}

fn input_events(events: &Vec<clap_event_param_value>) -> clap_input_events {
    unsafe extern "C" fn size(list: *const clap_input_events) -> u32 {
        (*(*list).ctx.cast::<Vec<clap_event_param_value>>()).len() as u32
    }
    unsafe extern "C" fn get(list: *const clap_input_events, i: u32) -> *const clap_event_header {
        &(&*(*list).ctx.cast::<Vec<clap_event_param_value>>())[i as usize].header
    }
    clap_input_events {
        ctx: (events as *const Vec<clap_event_param_value>)
            .cast_mut()
            .cast(),
        size: Some(size),
        get: Some(get),
    }
}

fn output_events() -> clap_output_events {
    unsafe extern "C" fn push(_: *const clap_output_events, _: *const clap_event_header) -> bool {
        true
    }
    clap_output_events {
        ctx: null_mut(),
        try_push: Some(push),
    }
}
