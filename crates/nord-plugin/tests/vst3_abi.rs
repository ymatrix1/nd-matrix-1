//! The VST3 wrapper driven through its COM ABI, the way a host loads it: factory and class,
//! component state saved and restored into a second instance, a processed note, and teardown
//! while active. This is the part of the VST3 host checklist
//! (`docs/HOST_COMPATIBILITY.md` 7.10) that needs no DAW. The editor view is not opened.
#![cfg(feature = "vst3")]

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void, CStr};

use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, Event, Event_, IAudioProcessor, IAudioProcessorTrait,
    IComponent, IComponentTrait, IEditController, IEditControllerTrait, IEventList,
    IEventListTrait, ProcessData, ProcessModes_, ProcessSetup, SymbolicSampleSizes_,
};
use vst3::Steinberg::{
    int32, int64, kResultOk, tresult, IBStream, IBStreamTrait, IBStream_, IPluginBaseTrait,
    IPluginFactory, IPluginFactoryTrait, PClassInfo,
};
use vst3::{Class, ComPtr, ComWrapper, Interface};

// Also links the plugin library, which exports the entry point below.
use nih_plug::prelude::Vst3Plugin;
use nord_plugin::NdMatrix1Plugin;

extern "system" {
    fn GetPluginFactory() -> *mut c_void;
}

const BLOCK: usize = 512;

/// The host's state stream: a byte vector with a position.
#[derive(Default)]
struct Stream {
    bytes: RefCell<Vec<u8>>,
    pos: Cell<usize>,
}

impl Class for Stream {
    type Interfaces = (IBStream,);
}

impl IBStreamTrait for Stream {
    unsafe fn read(&self, buffer: *mut c_void, n: int32, done: *mut int32) -> tresult {
        let bytes = self.bytes.borrow();
        let pos = self.pos.get().min(bytes.len());
        let n = (n.max(0) as usize).min(bytes.len() - pos);
        std::ptr::copy_nonoverlapping(bytes[pos..].as_ptr(), buffer.cast::<u8>(), n);
        self.pos.set(pos + n);
        if !done.is_null() {
            *done = n as int32;
        }
        kResultOk
    }

    unsafe fn write(&self, buffer: *mut c_void, n: int32, done: *mut int32) -> tresult {
        let data = std::slice::from_raw_parts(buffer.cast::<u8>(), n.max(0) as usize);
        let mut bytes = self.bytes.borrow_mut();
        let pos = self.pos.get();
        if bytes.len() < pos + data.len() {
            bytes.resize(pos + data.len(), 0);
        }
        bytes[pos..pos + data.len()].copy_from_slice(data);
        self.pos.set(pos + data.len());
        if !done.is_null() {
            *done = n;
        }
        kResultOk
    }

    unsafe fn seek(&self, pos: int64, mode: int32, result: *mut int64) -> tresult {
        use IBStream_::IStreamSeekMode_::{kIBSeekCur, kIBSeekEnd};
        let base = match mode {
            m if m == kIBSeekCur as int32 => self.pos.get() as int64,
            m if m == kIBSeekEnd as int32 => self.bytes.borrow().len() as int64,
            _ => 0,
        };
        let new = (base + pos).max(0);
        self.pos.set(new as usize);
        if !result.is_null() {
            *result = new;
        }
        kResultOk
    }

    unsafe fn tell(&self, pos: *mut int64) -> tresult {
        *pos = self.pos.get() as int64;
        kResultOk
    }
}

struct Events(Vec<Event>);

impl Class for Events {
    type Interfaces = (IEventList,);
}

impl IEventListTrait for Events {
    unsafe fn getEventCount(&self) -> int32 {
        self.0.len() as int32
    }

    unsafe fn getEvent(&self, index: int32, e: *mut Event) -> tresult {
        match self.0.get(index as usize) {
            Some(ev) => {
                *e = *ev;
                kResultOk
            }
            None => 1,
        }
    }

    unsafe fn addEvent(&self, _e: *mut Event) -> tresult {
        kResultOk
    }
}

fn factory() -> ComPtr<IPluginFactory> {
    // SAFETY: the entry point returns an owned factory reference.
    unsafe { ComPtr::from_raw(GetPluginFactory().cast()).expect("factory") }
}

fn class_info(f: &ComPtr<IPluginFactory>) -> PClassInfo {
    // SAFETY: a zeroed `PClassInfo` is a valid out parameter.
    unsafe {
        let mut info: PClassInfo = std::mem::zeroed();
        assert_eq!(f.getClassInfo(0, &mut info), kResultOk);
        info
    }
}

/// One instance, initialized without a host context, deactivated and terminated on drop.
struct Instance {
    component: ComPtr<IComponent>,
    active: bool,
}

impl Instance {
    fn new() -> Self {
        let f = factory();
        let info = class_info(&f);
        let mut obj: *mut c_void = std::ptr::null_mut();
        // SAFETY: class and interface ids are 16 bytes, `obj` receives an owned reference.
        unsafe {
            assert_eq!(
                f.createInstance(
                    info.cid.as_ptr(),
                    IComponent::IID.as_ptr().cast::<c_char>(),
                    &mut obj,
                ),
                kResultOk
            );
            let component = ComPtr::<IComponent>::from_raw(obj.cast()).expect("component");
            assert_eq!(component.initialize(std::ptr::null_mut()), kResultOk);
            Self {
                component,
                active: false,
            }
        }
    }

    fn controller(&self) -> ComPtr<IEditController> {
        self.component.cast().expect("edit controller")
    }

    fn processor(&self) -> ComPtr<IAudioProcessor> {
        self.component.cast().expect("audio processor")
    }

    fn save(&self) -> Vec<u8> {
        let stream = ComWrapper::new(Stream::default());
        let ptr = stream.to_com_ptr::<IBStream>().unwrap();
        // SAFETY: the stream outlives the call.
        unsafe { assert_eq!(self.component.getState(ptr.as_ptr()), kResultOk) };
        let bytes = stream.bytes.borrow().clone();
        bytes
    }

    fn restore(&self, bytes: &[u8]) {
        let stream = ComWrapper::new(Stream {
            bytes: RefCell::new(bytes.to_vec()),
            pos: Cell::new(0),
        });
        let ptr = stream.to_com_ptr::<IBStream>().unwrap();
        // SAFETY: the stream outlives the call.
        unsafe { assert_eq!(self.component.setState(ptr.as_ptr()), kResultOk) };
    }

    fn activate(&mut self) {
        let mut setup = ProcessSetup {
            processMode: ProcessModes_::kRealtime as int32,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as int32,
            maxSamplesPerBlock: BLOCK as int32,
            sampleRate: 48_000.0,
        };
        // SAFETY: host call order: setup, activate, start processing.
        unsafe {
            assert_eq!(self.processor().setupProcessing(&mut setup), kResultOk);
            assert_eq!(self.component.setActive(1), kResultOk);
            self.processor().setProcessing(1);
        }
        self.active = true;
    }

    /// Processes one block with main and aux stereo outputs; returns the peak of the main pair.
    fn process(&self, events: Vec<Event>) -> f32 {
        let mut audio = [[0.0f32; BLOCK]; 4];
        let mut channels: Vec<*mut f32> = audio.iter_mut().map(|c| c.as_mut_ptr()).collect();
        let (main, aux) = channels.split_at_mut(2);
        let bus = |c: &mut [*mut f32]| AudioBusBuffers {
            numChannels: 2,
            silenceFlags: 0,
            __field0: AudioBusBuffers__type0 {
                channelBuffers32: c.as_mut_ptr(),
            },
        };
        let mut outputs = [bus(main), bus(aux)];
        let events = ComWrapper::new(Events(events));
        let events = events.to_com_ptr::<IEventList>().unwrap();
        // SAFETY: all other fields of `ProcessData` may be null / zero.
        unsafe {
            let mut data: ProcessData = std::mem::zeroed();
            data.processMode = ProcessModes_::kRealtime as int32;
            data.symbolicSampleSize = SymbolicSampleSizes_::kSample32 as int32;
            data.numSamples = BLOCK as int32;
            data.numOutputs = 2;
            data.outputs = outputs.as_mut_ptr();
            data.inputEvents = events.as_ptr();
            assert_eq!(self.processor().process(&mut data), kResultOk);
        }
        assert!(audio.iter().flatten().all(|v| v.is_finite()));
        audio[..2].iter().flatten().fold(0.0, |m, v| m.max(v.abs()))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: reverse of the call order in `new` / `activate`.
        unsafe {
            if self.active {
                self.processor().setProcessing(0);
                self.component.setActive(0);
            }
            self.component.terminate();
        }
    }
}

fn note_on(pitch: i16) -> Event {
    // SAFETY: a zeroed event is a note-on of pitch 0 on channel 0 once the type is set.
    unsafe {
        let mut e: Event = std::mem::zeroed();
        e.r#type = Event_::EventTypes_::kNoteOnEvent as u16;
        e.__field0.noteOn.pitch = pitch;
        e.__field0.noteOn.velocity = 0.8;
        e.__field0.noteOn.noteId = -1;
        e
    }
}

#[test]
fn the_factory_lists_one_instrument_under_the_pinned_class_id() {
    let f = factory();
    // SAFETY: plain query.
    assert_eq!(unsafe { f.countClasses() }, 1);
    let info = class_info(&f);
    let cid: Vec<u8> = info.cid.iter().map(|&c| c as u8).collect();
    // `plugin_ids` pins the bytes per platform (Windows uses the COM GUID order).
    assert_eq!(cid, <NdMatrix1Plugin as Vst3Plugin>::PLATFORM_VST3_CLASS_ID);
    // SAFETY: the factory writes NUL-terminated strings.
    let (name, category) = unsafe {
        (
            CStr::from_ptr(info.name.as_ptr()),
            CStr::from_ptr(info.category.as_ptr()),
        )
    };
    assert_eq!(name.to_str(), Ok("ND Matrix 1"));
    assert_eq!(category.to_str(), Ok("Audio Module Class"));
}

#[test]
fn saved_state_restores_parameters_into_a_second_instance_only() {
    let first = Instance::new();
    let controller = first.controller();
    // SAFETY: queries and writes on an initialized controller.
    let (id, default, changed) = unsafe {
        let mut found = None;
        for i in 0..controller.getParameterCount() {
            let mut p = std::mem::zeroed();
            assert_eq!(controller.getParameterInfo(i, &mut p), kResultOk);
            let title: Vec<u16> = p.title.iter().copied().take_while(|&c| c != 0).collect();
            if String::from_utf16_lossy(&title) == "Master Level" {
                found = Some(p.id);
                break;
            }
        }
        let id = found.expect("Master Level");
        let default = controller.getParamNormalized(id);
        assert_eq!(controller.setParamNormalized(id, 0.25), kResultOk);
        (id, default, controller.getParamNormalized(id))
    };
    assert!((changed - 0.25).abs() < 1e-3 && (default - changed).abs() > 0.1);

    let second = Instance::new();
    // SAFETY: plain query.
    let read = |i: &Instance| unsafe { i.controller().getParamNormalized(id) };
    assert_eq!(read(&second), default, "instances are independent");
    let saved = first.save();
    assert!(!saved.is_empty());
    second.restore(&saved);
    assert!((read(&second) - changed).abs() < 1e-6);
    assert_eq!(
        second.save(),
        saved,
        "a restored project saves the same state"
    );
}

#[test]
fn a_note_sounds_and_an_active_instance_can_be_removed() {
    let mut plugin = Instance::new();
    plugin.activate();
    let mut peak = plugin.process(vec![note_on(60)]);
    for _ in 0..20 {
        peak = peak.max(plugin.process(Vec::new()));
    }
    assert!(peak > 0.001, "silent: {peak}");
    // Dropped with the note still held.
    drop(plugin);
}
