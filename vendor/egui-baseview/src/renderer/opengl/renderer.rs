use baseview::{PhySize, Window};
use egui::FullOutput;
use egui_glow::Painter;
use std::sync::Arc;

#[cfg(windows)]
use super::copy_present::{self, Canvas, HiddenGl};
use super::present_plan::CopyPresent;
#[cfg(windows)]
use super::present_plan::try_setup;
use super::OpenGlError;
#[cfg(windows)]
use raw_window_handle::HasRawWindowHandle;

#[derive(Debug, Clone)]
pub struct GraphicsConfig {
    /// Controls whether to apply dithering to minimize banding artifacts.
    ///
    /// Dithering assumes an sRGB output and thus will apply noise to any input value that lies between
    /// two 8bit values after applying the sRGB OETF function, i.e. if it's not a whole 8bit value in "gamma space".
    /// This means that only inputs from texture interpolation and vertex colors should be affected in practice.
    ///
    /// Defaults to true.
    pub dithering: bool,

    /// Needed for cross compiling for VirtualBox VMSVGA driver with OpenGL ES 2.0 and OpenGL 2.1 which doesn't support SRGB texture.
    /// See <https://github.com/emilk/egui/pull/1993>.
    ///
    /// For OpenGL ES 2.0: set this to [`egui_glow::ShaderVersion::Es100`] to solve blank texture problem (by using the "fallback shader").
    pub shader_version: Option<egui_glow::ShaderVersion>,

    /// NOTE (nd matrix 1): issue #994. Whether to copy the frame to the window instead of letting
    /// the GL driver present it (`copy_present.rs`). Windows only.
    pub copy_present: CopyPresent,
}

impl Default for GraphicsConfig {
    fn default() -> Self {
        Self {
            shader_version: None,
            dithering: true,
            copy_present: CopyPresent::Auto,
        }
    }
}

/// The copy path: a hidden window's context and everything that draws in it.
#[cfg(windows)]
struct CopyBackend {
    hidden: HiddenGl,
    glow_context: Arc<egui_glow::glow::Context>,
    painter: Painter,
}

#[cfg(windows)]
impl CopyBackend {
    /// Does everything on the copy path that can fail, a first offscreen canvas included.
    fn new(config: &GraphicsConfig) -> Option<Self> {
        let hidden = HiddenGl::new()?;
        hidden.make_current();
        // Shaders (GL 2.0) and framebuffers (GL 3.0): a software context has neither.
        for name in ["glCreateShader", "glGenFramebuffers"] {
            if hidden.get_proc_address(name).is_null() {
                log::error!("the hidden GL context has no {name}");
                return None;
            }
        }
        #[allow(clippy::arc_with_non_send_sync)]
        // SAFETY: the context is current.
        let glow_context = Arc::new(unsafe {
            egui_glow::glow::Context::from_loader_function(|s| hidden.get_proc_address(s))
        });
        let mut painter = Painter::new(
            Arc::clone(&glow_context),
            "",
            config.shader_version,
            config.dithering,
        )
        .map_err(|err| log::error!("no painter for the copy path: {err}"))
        .ok()?;
        let mut canvas = Canvas::default();
        let drawable = canvas.bind(&glow_context, (16, 16));
        canvas.free(&glow_context);
        if !drawable {
            painter.destroy();
            return None;
        }
        hidden.make_not_current();
        Some(Self {
            hidden,
            glow_context,
            painter,
        })
    }
}

/// The copy path, set up before the window opens: if that fails, the window can still be opened
/// with a GL context of its own.
#[derive(Default)]
pub struct Prepared {
    #[cfg(windows)]
    copy: Option<Box<CopyBackend>>,
}

// SAFETY: baseview's Windows `open` calls the window builder on the thread that called it, before
// it returns (`win/window.rs`), so the context and window handles in here never change threads.
#[cfg(windows)]
unsafe impl Send for Prepared {}

impl Prepared {
    /// Sets the copy path up if `config` asks for it, and turns copying off if it cannot be.
    pub fn new(config: &mut GraphicsConfig) -> Self {
        #[cfg(windows)]
        if config.copy_present == CopyPresent::Always {
            let copy = try_setup(|| CopyBackend::new(config)).map(Box::new);
            if copy.is_none() {
                log::error!("no copy path, the GL driver presents the editor");
                config.copy_present = CopyPresent::Never;
            }
            return Self { copy };
        }
        let _ = config;
        Self::default()
    }

    /// Whether the window must stay free of a GL context.
    pub fn copies(&self) -> bool {
        #[cfg(windows)]
        return self.copy.is_some();
        #[cfg(not(windows))]
        false
    }
}

pub struct Renderer {
    glow_context: Arc<egui_glow::glow::Context>,
    painter: Painter,
    #[cfg(windows)]
    copy: Option<(HiddenGl, Canvas)>,
}

impl Renderer {
    pub fn new(
        window: &Window,
        config: GraphicsConfig,
        prepared: Prepared,
    ) -> Result<Self, OpenGlError> {
        #[cfg(windows)]
        if let Some(backend) = prepared.copy {
            return Ok(Self::copying(*backend));
        }
        #[cfg(not(windows))]
        let _ = prepared;
        let context = window.gl_context().ok_or(OpenGlError::NoContext)?;
        unsafe {
            context.make_current();
        }

        #[allow(clippy::arc_with_non_send_sync)]
        let glow_context = Arc::new(unsafe {
            egui_glow::glow::Context::from_loader_function(|s| context.get_proc_address(s))
        });

        // The first viewport of a context is the size the driver gave the window. A smaller one than
        // the window is the driver error that `copy_present.rs` describes.
        #[cfg(windows)]
        {
            use egui_glow::glow::HasContext as _;
            let mut viewport = [0i32; 4];
            // SAFETY: the context is current and `GL_VIEWPORT` returns four integers.
            unsafe {
                glow_context.get_parameter_i32_slice(egui_glow::glow::VIEWPORT, &mut viewport)
            };
            let width = copy_present::client_width(window.raw_window_handle());
            if config.copy_present.switches(viewport[2], width) {
                // SAFETY: the context was made current above and is again if the copy path fails.
                unsafe { context.make_not_current() };
                if let Some(backend) = try_setup(|| CopyBackend::new(&config)) {
                    return Ok(Self::copying(backend));
                }
                unsafe { context.make_current() };
            }
        }

        let painter = egui_glow::Painter::new(
            Arc::clone(&glow_context),
            "",
            config.shader_version,
            config.dithering,
        )
        .map_err(OpenGlError::CreatePainter)?;

        unsafe {
            context.make_not_current();
        }

        Ok(Self {
            glow_context,
            painter,
            #[cfg(windows)]
            copy: None,
        })
    }

    /// A renderer that copies its frames to the window (`copy_present.rs`).
    #[cfg(windows)]
    fn copying(backend: CopyBackend) -> Self {
        Self {
            glow_context: backend.glow_context,
            painter: backend.painter,
            copy: Some((backend.hidden, Canvas::default())),
        }
    }

    pub fn max_texture_side(&self) -> usize {
        self.painter.max_texture_side()
    }

    pub fn render(
        &mut self,
        window: &Window,
        bg_color: egui::Rgba,
        physical_size: PhySize,
        pixels_per_point: f32,
        egui_ctx: &mut egui::Context,
        full_output: &mut FullOutput,
    ) {
        let PhySize {
            width: canvas_width,
            height: canvas_height,
        } = physical_size;

        let shapes = std::mem::take(&mut full_output.shapes);
        let textures_delta = &mut full_output.textures_delta;

        let context = window.gl_context();
        #[cfg(windows)]
        let context = context.filter(|_| self.copy.is_none());
        if let Some(context) = context {
            unsafe {
                context.make_current();
            }
        }
        #[cfg(windows)]
        if let Some((hidden, canvas)) = &mut self.copy {
            hidden.make_current();
            if !canvas.bind(&self.glow_context, (canvas_width, canvas_height)) {
                if canvas_width != 0 && canvas_height != 0 {
                    log::error!("no offscreen canvas of {canvas_width} x {canvas_height}");
                }
                // Nothing to draw into: keep the last picture on screen. egui sends a texture
                // change only once, so it is applied all the same.
                for (id, image_delta) in &textures_delta.set {
                    self.painter.set_texture(*id, image_delta);
                }
                for id in textures_delta.free.drain(..) {
                    self.painter.free_texture(id);
                }
                hidden.make_not_current();
                return;
            }
        }

        unsafe {
            use egui_glow::glow::HasContext as _;
            self.glow_context
                .clear_color(bg_color.r(), bg_color.g(), bg_color.b(), bg_color.a());
            self.glow_context.clear(egui_glow::glow::COLOR_BUFFER_BIT);
        }

        for (id, image_delta) in &textures_delta.set {
            self.painter.set_texture(*id, image_delta);
        }

        let clipped_primitives = egui_ctx.tessellate(shapes, pixels_per_point);
        let dimensions: [u32; 2] = [canvas_width, canvas_height];

        self.painter
            .paint_primitives(dimensions, pixels_per_point, &clipped_primitives);

        for id in textures_delta.free.drain(..) {
            self.painter.free_texture(id);
        }

        #[cfg(windows)]
        if let Some((hidden, canvas)) = &mut self.copy {
            canvas.show(&self.glow_context, window.raw_window_handle());
            hidden.make_not_current();
        }
        if let Some(context) = context {
            unsafe {
                context.swap_buffers();
                context.make_not_current();
            }
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some((hidden, canvas)) = &mut self.copy {
            hidden.make_current();
            canvas.free(&self.glow_context);
        }
        self.painter.destroy();
        #[cfg(windows)]
        if let Some((hidden, _)) = &self.copy {
            hidden.make_not_current();
        }
    }
}
