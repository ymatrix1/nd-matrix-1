use baseview::{PhySize, Window};
use egui::FullOutput;
use egui_glow::Painter;
use std::sync::Arc;

#[cfg(windows)]
use super::copy_present::{self, Canvas, HiddenGl};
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

    /// NOTE (nd matrix 1): issue #994. Copy the frame to the window instead of letting the GL driver
    /// present it (`copy_present.rs`). Windows only.
    pub copy_present: bool,
}

impl Default for GraphicsConfig {
    fn default() -> Self {
        Self {
            shader_version: None,
            dithering: true,
            copy_present: false,
        }
    }
}

pub struct Renderer {
    glow_context: Arc<egui_glow::glow::Context>,
    painter: Painter,
    #[cfg(windows)]
    copy: Option<(HiddenGl, Canvas)>,
}

impl Renderer {
    pub fn new(window: &Window, config: GraphicsConfig) -> Result<Self, OpenGlError> {
        #[cfg(windows)]
        if config.copy_present {
            return Self::copying(config);
        }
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
            if viewport[2] > 0 && viewport[2] * 10 < width * 9 {
                // SAFETY: the context was made current above.
                unsafe { context.make_not_current() };
                return Self::copying(config);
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
    fn copying(config: GraphicsConfig) -> Result<Self, OpenGlError> {
        let hidden = HiddenGl::new().ok_or(OpenGlError::NoContext)?;
        hidden.make_current();
        #[allow(clippy::arc_with_non_send_sync)]
        // SAFETY: the context is current.
        let glow_context = Arc::new(unsafe {
            egui_glow::glow::Context::from_loader_function(|s| hidden.get_proc_address(s))
        });
        let painter = egui_glow::Painter::new(
            Arc::clone(&glow_context),
            "",
            config.shader_version,
            config.dithering,
        )
        .map_err(OpenGlError::CreatePainter)?;
        hidden.make_not_current();
        Ok(Self {
            glow_context,
            painter,
            copy: Some((hidden, Canvas::default())),
        })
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
                log::error!("no offscreen canvas of {canvas_width} x {canvas_height}");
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
