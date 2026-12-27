//! A minimal VST3 host over the COM ABI: factory, one instance, state streams, events and
//! automation. Each test binary uses the part it needs.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_void};

use vst3::Steinberg::Vst::{
    AudioBusBuffers, AudioBusBuffers__type0, Event, Event_, IAudioProcessor, IAudioProcessorTrait,
    IComponent, IComponentTrait, IEditController, IEventList, IEventListTrait, IParamValueQueue,
    IParamValueQueueTrait, IParameterChanges, IParameterChangesTrait, ProcessData, ProcessModes_,
    ProcessSetup, SymbolicSampleSizes_,
};
use vst3::Steinberg::{
    int32, int64, kResultOk, tresult, IBStream, IBStreamTrait, IBStream_, IPluginBaseTrait,
    IPluginFactory, IPluginFactoryTrait, PClassInfo,
};
use vst3::{Class, ComPtr, ComWrapper, Interface};

// Links the plugin library, which exports the entry point below.
use nord_plugin as _;

extern "system" {
    fn GetPluginFactory() -> *mut c_void;
}

pub const BLOCK: usize = 512;

/// The host's state stream: a byte vector with a position.
#[derive(Default)]
pub struct Stream {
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

pub struct Events(Vec<Event>);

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

pub fn factory() -> ComPtr<IPluginFactory> {
    // SAFETY: the entry point returns an owned factory reference.
    unsafe { ComPtr::from_raw(GetPluginFactory().cast()).expect("factory") }
}

pub fn class_info(f: &ComPtr<IPluginFactory>) -> PClassInfo {
    // SAFETY: a zeroed `PClassInfo` is a valid out parameter.
    unsafe {
        let mut info: PClassInfo = std::mem::zeroed();
        assert_eq!(f.getClassInfo(0, &mut info), kResultOk);
        info
    }
}

/// One instance, initialized without a host context, deactivated and terminated on drop.
pub struct Instance {
    pub component: ComPtr<IComponent>,
    active: bool,
}

impl Instance {
    pub fn new() -> Self {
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

    pub fn controller(&self) -> ComPtr<IEditController> {
        self.component.cast().expect("edit controller")
    }

    pub fn processor(&self) -> ComPtr<IAudioProcessor> {
        self.component.cast().expect("audio processor")
    }

    pub fn save(&self) -> Vec<u8> {
        let stream = ComWrapper::new(Stream::default());
        let ptr = stream.to_com_ptr::<IBStream>().unwrap();
        // SAFETY: the stream outlives the call.
        unsafe { assert_eq!(self.component.getState(ptr.as_ptr()), kResultOk) };
        let bytes = stream.bytes.borrow().clone();
        bytes
    }

    pub fn restore(&self, bytes: &[u8]) {
        let stream = ComWrapper::new(Stream {
            bytes: RefCell::new(bytes.to_vec()),
            pos: Cell::new(0),
        });
        let ptr = stream.to_com_ptr::<IBStream>().unwrap();
        // SAFETY: the stream outlives the call.
        unsafe { assert_eq!(self.component.setState(ptr.as_ptr()), kResultOk) };
    }

    pub fn activate(&mut self) {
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
    pub fn process(&self, events: Vec<Event>) -> f32 {
        self.process_with(events, Vec::new())
    }

    /// [`Self::process`] with automation: `(parameter id, normalized value)` points at frame 0.
    pub fn process_with(&self, events: Vec<Event>, automation: Vec<(u32, f64)>) -> f32 {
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
            let changes = ComWrapper::new(Changes::new(automation));
            let changes = changes.to_com_ptr::<IParameterChanges>().unwrap();
            data.inputParameterChanges = changes.as_ptr();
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

pub fn note_on(pitch: i16) -> Event {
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

/// One automation point of one parameter.
struct Queue(u32, f64);

impl Class for Queue {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for Queue {
    unsafe fn getParameterId(&self) -> u32 {
        self.0
    }

    unsafe fn getPointCount(&self) -> int32 {
        1
    }

    unsafe fn getPoint(&self, _index: int32, offset: *mut int32, value: *mut f64) -> tresult {
        *offset = 0;
        *value = self.1;
        kResultOk
    }

    unsafe fn addPoint(&self, _offset: int32, _value: f64, _index: *mut int32) -> tresult {
        1
    }
}

struct Changes(Vec<ComWrapper<Queue>>);

impl Changes {
    fn new(points: Vec<(u32, f64)>) -> Self {
        Self(
            points
                .into_iter()
                .map(|(id, v)| ComWrapper::new(Queue(id, v)))
                .collect(),
        )
    }
}

impl Class for Changes {
    type Interfaces = (IParameterChanges,);
}

impl IParameterChangesTrait for Changes {
    unsafe fn getParameterCount(&self) -> int32 {
        self.0.len() as int32
    }

    unsafe fn getParameterData(&self, index: int32) -> *mut IParamValueQueue {
        self.0
            .get(index as usize)
            .map_or(std::ptr::null_mut(), |q| {
                q.as_com_ref::<IParamValueQueue>().unwrap().as_ptr()
            })
    }

    unsafe fn addParameterData(&self, _id: *const u32, _i: *mut int32) -> *mut IParamValueQueue {
        std::ptr::null_mut()
    }
}
