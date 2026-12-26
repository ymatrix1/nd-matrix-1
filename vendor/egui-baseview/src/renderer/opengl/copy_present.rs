//! Shows the frame without the GL driver's window surface (nd matrix 1, issue #994).
//!
//! NVIDIA's Windows driver sizes that surface on threads of its own, which run at the DPI awareness
//! of the process. Ableton Live and Cubase make only their plugin windows DPI aware, so on a 300 %
//! screen the driver keeps a third of the pixels and enlarges them: only the bottom left corner of
//! the editor shows, three times too big.
//!
//! Here GL belongs to a hidden window and draws into a texture; the pixels are read back and copied
//! to the editor's window with GDI, one to one. The visible window never gets a GL pixel format.

use super::target_slot::Slot;
use egui_glow::glow::{self, HasContext as _};
use raw_window_handle::RawWindowHandle;
use std::ffi::{c_char, c_void, CString};
use std::sync::Arc;

type Handle = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct PixelFormat {
    size: u16,
    version: u16,
    flags: u32,
    pixel_type: u8,
    color_bits: u8,
    skipped: [u8; 6],
    alpha_bits: u8,
    skipped2: [u8; 6],
    depth_bits: u8,
    stencil_bits: u8,
    skipped3: [u8; 3],
    masks: [u32; 3],
}

const PFD_DRAW_TO_WINDOW: u32 = 0x4;
const PFD_SUPPORT_OPENGL: u32 = 0x20;

#[repr(C)]
#[derive(Default)]
struct BitmapHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    image_size: u32,
    resolution: [i32; 2],
    colors: [u32; 2],
}

#[link(name = "user32")]
extern "system" {
    #[allow(clippy::too_many_arguments)]
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: Handle,
    ) -> Handle;
    fn GetClientRect(hwnd: Handle, rect: *mut [i32; 4]) -> i32;
    fn DestroyWindow(hwnd: Handle) -> i32;
    fn GetDC(hwnd: Handle) -> Handle;
    fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn ChoosePixelFormat(dc: Handle, format: *const PixelFormat) -> i32;
    fn SetPixelFormat(dc: Handle, index: i32, format: *const PixelFormat) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn SetDIBitsToDevice(
        dc: Handle,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        source_x: i32,
        source_y: i32,
        first_line: u32,
        lines: u32,
        bits: *const c_void,
        header: *const BitmapHeader,
        usage: u32,
    ) -> i32;
}

#[link(name = "opengl32")]
extern "system" {
    fn wglCreateContext(dc: Handle) -> Handle;
    fn wglDeleteContext(context: Handle) -> i32;
    fn wglMakeCurrent(dc: Handle, context: Handle) -> i32;
    fn wglGetProcAddress(name: *const c_char) -> *const c_void;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> Handle;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *const c_void;
}

/// Client width of the window in pixels, 0 if unknown.
pub fn client_width(window: RawWindowHandle) -> i32 {
    let RawWindowHandle::Win32(handle) = window else {
        return 0;
    };
    let mut rect = [0i32; 4];
    // SAFETY: a `RECT` is four integers; an invalid handle only fails the call.
    unsafe { GetClientRect(handle.hwnd, &mut rect) };
    rect[2]
}

/// A GL context on a hidden window.
pub struct HiddenGl {
    hwnd: Handle,
    dc: Handle,
    context: Handle,
}

impl HiddenGl {
    pub fn new() -> Option<Self> {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let format = PixelFormat {
            size: std::mem::size_of::<PixelFormat>() as u16,
            version: 1,
            flags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL,
            color_bits: 32,
            ..Default::default()
        };
        let null = std::ptr::null_mut();
        // SAFETY: plain Win32 calls on handles created here; every failure is checked, and the
        // partly built value cleans up in `Drop`.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                16,
                16,
                null,
                null,
                null,
                null,
            );
            if hwnd.is_null() {
                return None;
            }
            let mut gl = Self {
                hwnd,
                dc: GetDC(hwnd),
                context: null,
            };
            let index = ChoosePixelFormat(gl.dc, &format);
            if index == 0 || SetPixelFormat(gl.dc, index, &format) == 0 {
                return None;
            }
            gl.context = wglCreateContext(gl.dc);
            (!gl.context.is_null()).then_some(gl)
        }
    }

    pub fn make_current(&self) {
        // SAFETY: both handles live as long as `self`.
        unsafe { wglMakeCurrent(self.dc, self.context) };
    }

    pub fn make_not_current(&self) {
        // SAFETY: releasing the current context takes no handle.
        unsafe { wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut()) };
    }

    /// The context must be current.
    pub fn get_proc_address(&self, name: &str) -> *const c_void {
        let Ok(name) = CString::new(name) else {
            return std::ptr::null();
        };
        // SAFETY: `name` is a C string and `opengl32.dll` is linked, so it is loaded.
        unsafe {
            let address = wglGetProcAddress(name.as_ptr());
            // Some drivers answer 1, 2, 3 or -1 for "not found".
            if !matches!(address as isize, -1..=3) {
                return address;
            }
            GetProcAddress(GetModuleHandleA(c"opengl32.dll".as_ptr()), name.as_ptr())
        }
    }
}

impl Drop for HiddenGl {
    fn drop(&mut self) {
        // SAFETY: the handles were created in `new` on this thread and are not used afterwards.
        unsafe {
            if !self.context.is_null() {
                self.make_not_current();
                wglDeleteContext(self.context);
            }
            ReleaseDC(self.hwnd, self.dc);
            DestroyWindow(self.hwnd);
        }
    }
}

/// A framebuffer and the texture it draws into.
type Target = (glow::Framebuffer, glow::Texture);

/// The texture the frame is drawn into, and its pixels in memory.
#[derive(Default)]
pub struct Canvas {
    target: Slot<Target>,
    pixels: Vec<u8>,
}

impl Canvas {
    /// Makes the canvas `size` large and the target of the following draw calls. `false` means
    /// there is no canvas: draw and show nothing.
    pub fn bind(&mut self, gl: &Arc<glow::Context>, size: (u32, u32)) -> bool {
        // SAFETY: the context of `gl` is current; the objects are created and freed with it.
        let complete = |(buffer, _): Target| unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(buffer));
            gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE
        };
        self.target
            .ensure(
                size,
                || create(gl, size),
                complete,
                |target| delete(gl, target),
            )
            .is_some()
    }

    /// Copies the drawn pixels to `window`.
    pub fn show(&mut self, gl: &Arc<glow::Context>, window: RawWindowHandle) {
        let RawWindowHandle::Win32(handle) = window else {
            return;
        };
        let Some((width, height)) = self.target.size() else {
            return;
        };
        self.pixels.resize(width as usize * height as usize * 4, 0);
        let header = BitmapHeader {
            size: std::mem::size_of::<BitmapHeader>() as u32,
            width: width as i32,
            // Positive: the first row is the bottom one, as GL returns them.
            height: height as i32,
            planes: 1,
            bit_count: 32,
            ..Default::default()
        };
        // SAFETY: the canvas is bound, `pixels` holds `width * height` BGRA pixels, and the header
        // describes exactly that buffer.
        unsafe {
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            gl.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::BGRA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut self.pixels)),
            );
            let dc = GetDC(handle.hwnd);
            SetDIBitsToDevice(
                dc,
                0,
                0,
                width,
                height,
                0,
                0,
                0,
                height,
                self.pixels.as_ptr().cast(),
                &header,
                0,
            );
            ReleaseDC(handle.hwnd, dc);
        }
    }

    /// The context must be current.
    pub fn free(&mut self, gl: &Arc<glow::Context>) {
        self.target.clear(|target| delete(gl, target));
    }
}

fn create(gl: &Arc<glow::Context>, size: (u32, u32)) -> Option<Target> {
    // SAFETY: the context of `gl` is current; a partly built target is deleted here.
    unsafe {
        let buffer = gl.create_framebuffer().ok()?;
        let Ok(texture) = gl.create_texture() else {
            gl.delete_framebuffer(buffer);
            return None;
        };
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            size.0 as i32,
            size.1 as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::NEAREST as i32,
        );
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(buffer));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        Some((buffer, texture))
    }
}

fn delete(gl: &Arc<glow::Context>, (buffer, texture): Target) {
    // SAFETY: both objects belong to the current context.
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.delete_framebuffer(buffer);
        gl.delete_texture(texture);
    }
}
