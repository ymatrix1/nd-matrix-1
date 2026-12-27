//! The editor embedded in a host window on Linux, VST3 and CLAP: opened and closed several
//! times, and reopened at the size the project saved. Neither wrapper lets the host resize the
//! window (nih-plug does not implement it), which is pinned here too.
#![cfg(all(target_os = "linux", feature = "vst3"))]

#[path = "support/clap_host.rs"]
mod clap_host;
#[path = "support/vst3_host.rs"]
mod vst3_host;
#[path = "support/x11_parent.rs"]
mod x11_parent;

use std::time::Duration;

use clap_sys::ext::gui::{
    clap_plugin_gui, clap_window, clap_window_handle, CLAP_EXT_GUI, CLAP_WINDOW_API_X11,
};
use vst3::ComPtr;
use vst3::Steinberg::Vst::IEditControllerTrait;
use vst3::Steinberg::{kResultOk, kResultTrue, IPlugView, IPlugViewTrait, ViewRect};
use x11_parent::Parent;

const OPENS: usize = 5;
/// Long enough for the window thread to draw some frames.
const SHOWN: Duration = Duration::from_millis(300);

fn view(plugin: &vst3_host::Instance) -> ComPtr<IPlugView> {
    // SAFETY: `createView` returns an owned reference.
    unsafe {
        let raw = plugin.controller().createView(c"editor".as_ptr());
        ComPtr::from_raw(raw).expect("editor view")
    }
}

fn size(view: &ComPtr<IPlugView>) -> (i32, i32) {
    // SAFETY: a zeroed rect is a valid out parameter.
    unsafe {
        let mut r: ViewRect = std::mem::zeroed();
        assert_eq!(view.getSize(&mut r), kResultOk);
        (r.right - r.left, r.bottom - r.top)
    }
}

fn open_and_close(view: &ComPtr<IPlugView>, parent: &Parent) {
    // SAFETY: the parent window outlives the attached view.
    unsafe {
        let handle = parent.window as *mut std::ffi::c_void;
        assert_eq!(
            view.attached(handle, c"X11EmbedWindowID".as_ptr()),
            kResultOk
        );
        parent.wait_for_children(1);
        std::thread::sleep(SHOWN);
        assert_eq!(view.removed(), kResultOk);
    }
    parent.wait_for_children(0);
}

/// One test function: the two formats must not open windows at the same time.
#[test]
fn the_editor_reopens_and_keeps_the_saved_size() {
    let Some(parent) = Parent::open() else {
        return;
    };

    // VST3.
    let first = vst3_host::Instance::new();
    let editor = view(&first);
    let default_size = size(&editor);
    // SAFETY: plain query.
    assert_ne!(unsafe { editor.canResize() }, kResultTrue);
    for _ in 0..OPENS {
        open_and_close(&editor, &parent);
        assert_eq!(size(&editor), default_size);
    }
    drop(editor);

    let saved = (default_size.0 - 120, default_size.1 - 80);
    let mut state: serde_json::Value = serde_json::from_slice(&first.save()).expect("JSON state");
    let field = &mut state["fields"]["editor-state"];
    let mut editor_state: serde_json::Value =
        serde_json::from_str(field.as_str().expect("editor-state")).unwrap();
    editor_state["size"] = serde_json::json!([saved.0, saved.1]);
    *field = editor_state.to_string().into();

    let second = vst3_host::Instance::new();
    second.restore(&serde_json::to_vec(&state).unwrap());
    let editor = view(&second);
    assert_eq!(size(&editor), saved, "the project's size");
    open_and_close(&editor, &parent);
    assert_eq!(size(&editor), saved);
    drop(editor);

    // CLAP.
    let plugin = clap_host::Instance::new();
    let gui: &clap_plugin_gui = plugin.extension(CLAP_EXT_GUI);
    let window = clap_window {
        api: CLAP_WINDOW_API_X11.as_ptr(),
        specific: clap_window_handle { x11: parent.window },
    };
    for _ in 0..OPENS {
        // SAFETY: CLAP's call order: create, size, set parent, show, destroy.
        unsafe {
            assert!(gui.create.unwrap()(
                plugin.plugin,
                CLAP_WINDOW_API_X11.as_ptr(),
                false
            ));
            assert!(!gui.can_resize.unwrap()(plugin.plugin));
            let (mut w, mut h) = (0, 0);
            assert!(gui.get_size.unwrap()(plugin.plugin, &mut w, &mut h));
            assert_eq!((w as i32, h as i32), default_size);
            assert!(gui.set_parent.unwrap()(plugin.plugin, &window));
            gui.show.unwrap()(plugin.plugin);
            parent.wait_for_children(1);
            std::thread::sleep(SHOWN);
            gui.destroy.unwrap()(plugin.plugin);
        }
        parent.wait_for_children(0);
    }
}
