//! The host's side of an embedded editor on X11: a top level window and its children.

use std::ptr::null_mut;
use std::time::{Duration, Instant};
use x11_dl::xlib::{Display, Window, Xlib};

pub struct Parent {
    xlib: Xlib,
    display: *mut Display,
    pub window: Window,
}

impl Parent {
    /// `None` without an X server. With `NS4_REQUIRE_DISPLAY` set that is a failure.
    pub fn open() -> Option<Self> {
        let xlib = Xlib::open().ok();
        let opened = xlib.and_then(|xlib| {
            // SAFETY: a null name means `$DISPLAY`.
            let display = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
            (!display.is_null()).then_some((xlib, display))
        });
        let Some((xlib, display)) = opened else {
            assert!(
                std::env::var_os("NS4_REQUIRE_DISPLAY").is_none(),
                "NS4_REQUIRE_DISPLAY is set and no X server answers"
            );
            eprintln!("skipped: no X server (run under xvfb-run)");
            return None;
        };
        // SAFETY: an open display; the window is mapped before it is handed out.
        let window = unsafe {
            let root = (xlib.XDefaultRootWindow)(display);
            let window = (xlib.XCreateSimpleWindow)(display, root, 0, 0, 1600, 1000, 0, 0, 0);
            (xlib.XMapWindow)(display, window);
            (xlib.XSync)(display, 0);
            window
        };
        Some(Self {
            xlib,
            display,
            window,
        })
    }

    fn children(&self) -> u32 {
        let (mut root, mut parent, mut list, mut n) = (0, 0, null_mut(), 0);
        // SAFETY: out parameters of the right types; the list is freed.
        unsafe {
            (self.xlib.XSync)(self.display, 0);
            (self.xlib.XQueryTree)(
                self.display,
                self.window,
                &mut root,
                &mut parent,
                &mut list,
                &mut n,
            );
            if !list.is_null() {
                (self.xlib.XFree)(list.cast());
            }
        }
        n
    }

    /// Waits up to five seconds for the window to have `n` children.
    pub fn wait_for_children(&self, n: u32) {
        let start = Instant::now();
        while self.children() != n {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{} child windows, expected {n}",
                self.children()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Parent {
    fn drop(&mut self) {
        // SAFETY: the window and display were opened in `open`.
        unsafe {
            (self.xlib.XDestroyWindow)(self.display, self.window);
            (self.xlib.XCloseDisplay)(self.display);
        }
    }
}
