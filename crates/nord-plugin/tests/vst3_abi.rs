//! The VST3 wrapper driven through its COM ABI, the way a host loads it: factory and class,
//! component state saved and restored into a second instance, a processed note, and teardown
//! while active. This is the part of the VST3 host checklist
//! (`docs/HOST_COMPATIBILITY.md` 7.10) that needs no DAW. The editor view is not opened.

#![cfg(feature = "vst3")]

#[path = "support/vst3_host.rs"]
mod vst3_host;

use std::ffi::CStr;

use nih_plug::prelude::Vst3Plugin;
use nord_plugin::NdMatrix1Plugin;
use vst3::Steinberg::Vst::IEditControllerTrait;
use vst3::Steinberg::{kResultOk, IPluginFactoryTrait};
use vst3_host::{class_info, factory, note_on, Instance};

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
