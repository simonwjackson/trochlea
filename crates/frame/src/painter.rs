//! Draws frames with OpenGL ES 3, into whatever is bound: the window of a toolkit, before it draws its own items.
//!
//! A frame of the video chip becomes an `EGLImage` and an external texture, and the driver turns its colours into
//! light. No pixel is copied. A frame in main memory goes into three textures, and a shader does the same.
//!
//! `docs/player.md` says what was measured, and which settings of the toolkit this needs.
#![allow(
    unsafe_code,
    reason = "OpenGL and EGL are C. Every call below needs the context that was current in `new`, and the painter cannot leave its thread"
)]

use std::{
    collections::VecDeque,
    ffi::{CStr, c_void},
};

use glow::{HasContext, PixelUnpackData};

use crate::{
    frame::{Colour, Frame, Matrix, Pixels, SharedPlane},
    frames::{Frames, Next},
    place::{Area, Turn, corners},
};

/// Why a frame does not get on the screen.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unpaintable {
    #[error("no OpenGL context is current")]
    NoContext,
    #[error("the graphics driver refused the painter: {0}")]
    Driver(String),
    /// The player has to decode with the processor here.
    #[error("the graphics driver takes no buffers from the video chip")]
    NoSharing,
    #[error("the graphics driver refused a buffer of the video chip: {0:#x}")]
    Refused(i32),
    #[error("a frame without all of its planes")]
    Broken,
}

const EXTERNAL: u32 = 0x8D65; // GL_TEXTURE_EXTERNAL_OES

const CORNERS: &str = "#version 300 es
in vec4 corner; out vec2 at;
void main() { at = corner.zw; gl_Position = vec4(corner.xy, 0.0, 1.0); }";
const FROM_CHIP: &str = "#version 300 es
#extension GL_OES_EGL_image_external_essl3 : require
precision mediump float;
uniform samplerExternalOES picture; in highp vec2 at; out vec4 colour;
void main() { colour = vec4(texture(picture, at).rgb, 1.0); }";
const FROM_MEMORY: &str = "#version 300 es
precision mediump float;
uniform sampler2D plane_y; uniform sampler2D plane_u; uniform sampler2D plane_v;
uniform mat3 light; uniform vec3 zero; in highp vec2 at; out vec4 colour;
void main() {
  vec3 yuv = vec3(texture(plane_y, at).r, texture(plane_u, at).r, texture(plane_v, at).r);
  colour = vec4(light * (yuv - zero), 1.0);
}";

type CreateImage =
    unsafe extern "C" fn(*mut c_void, *mut c_void, u32, *mut c_void, *const i32) -> *mut c_void;
type DestroyImage = unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32;
type TargetTexture = unsafe extern "C" fn(u32, *mut c_void);
type Current = unsafe extern "C" fn() -> *mut c_void;
type LastError = unsafe extern "C" fn() -> i32;

type Load<'a> = &'a dyn Fn(&CStr) -> *const c_void;

/// # Safety
/// `F` is the type of the C function `name`.
unsafe fn function<F: Copy>(load: Load<'_>, name: &CStr) -> Option<F> {
    let address = load(name);
    // SAFETY: the caller names the right type, and a pointer to a function has the size of a pointer.
    (!address.is_null()).then(|| unsafe { std::mem::transmute_copy(&address) })
}

/// What it takes to draw a buffer of the video chip.
struct Sharing {
    display: *mut c_void,
    create: CreateImage,
    destroy: DestroyImage,
    target: TargetTexture,
    error: LastError,
    program: glow::Program,
    texture: glow::Texture,
}

struct Planes {
    program: glow::Program,
    textures: [glow::Texture; 3],
    light: Option<glow::UniformLocation>,
    zero: Option<glow::UniformLocation>,
    /// The size that the textures have now.
    size: (u32, u32),
}

enum Shown {
    Nothing,
    /// The graphics chip may still read the last frames while the next one is drawn. So the one on the screen and the
    /// two before it stay.
    Shared {
        image: *mut c_void,
        held: VecDeque<Frame>,
    },
    Memory,
}

/// Frames that stay with the painter. The decoder needs that many buffers more.
const HELD: usize = 3;

/// Draws the newest frame. It belongs to the thread and the context it was made with.
pub struct Painter {
    gl: glow::Context,
    corners: glow::VertexArray,
    buffer: glow::Buffer,
    planes: Planes,
    sharing: Option<Sharing>,
    shown: Shown,
    size: (u32, u32),
}

impl std::fmt::Debug for Painter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painter")
            .field("shares", &self.sharing.is_some())
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Painter {
    /// `load` gives the functions of OpenGL and EGL by their names. Slint hands it to its rendering notifier.
    /// The context must be current now, and in every later call.
    ///
    /// # Errors
    /// [`Unpaintable::NoContext`] and [`Unpaintable::Driver`]. A driver that takes no buffers from the video chip is no
    /// error here: see [`Self::shares`].
    pub fn new(load: Load<'_>) -> Result<Self, Unpaintable> {
        // SAFETY: the type is the one in egl.h.
        let context = unsafe { function::<Current>(load, c"eglGetCurrentContext") };
        // SAFETY: it takes nothing and needs no context.
        if context.is_some_and(|context| unsafe { context() }.is_null()) {
            return Err(Unpaintable::NoContext);
        }
        // SAFETY: a context is current, so says the caller, and `load` gives its functions.
        unsafe {
            let gl = glow::Context::from_loader_function_cstr(|name| load(name));
            let planes = Planes::new(&gl)?;
            let sharing = Sharing::new(&gl, load);
            let corners = gl.create_vertex_array().map_err(Unpaintable::Driver)?;
            let buffer = gl.create_buffer().map_err(Unpaintable::Driver)?;
            Ok(Self {
                gl,
                corners,
                buffer,
                planes,
                sharing,
                shown: Shown::Nothing,
                size: (0, 0),
            })
        }
    }

    /// Whether frames of the video chip can be drawn. If not, tell the player with [`Frames::cannot_paint`], or use
    /// [`Self::follow`], which does.
    #[must_use]
    pub const fn shares(&self) -> bool {
        self.sharing.is_some()
    }

    /// The size of the picture that [`Self::draw`] draws now. `None`: there is none.
    #[must_use]
    pub const fn size(&self) -> Option<(u32, u32)> {
        match self.shown {
            Shown::Nothing => None,
            Shown::Shared { .. } | Shown::Memory => Some(self.size),
        }
    }

    /// Takes what the player has for the screen. This and [`Self::draw`] are all that a screen has to call.
    ///
    /// # Errors
    /// When the new frame cannot be drawn. The one before it stays, and the player hears of it.
    pub fn follow(&mut self, frames: &Frames) -> Result<(), Unpaintable> {
        match frames.take() {
            None => Ok(()),
            Some(Next::Nothing) => {
                self.nothing();
                Ok(())
            }
            Some(Next::Show(frame)) => self.show(frame).inspect_err(|why| {
                if matches!(why, Unpaintable::NoSharing | Unpaintable::Refused(_)) {
                    frames.cannot_paint();
                }
            }),
        }
    }

    /// Makes this the frame that [`Self::draw`] draws.
    ///
    /// # Errors
    /// See [`Unpaintable`]. The frame before it stays.
    pub fn show(&mut self, frame: Frame) -> Result<(), Unpaintable> {
        let size = (frame.width, frame.height);
        match &frame.pixels {
            Pixels::Shared {
                format,
                modifier,
                planes,
                ..
            } => {
                let sharing = self.sharing.as_ref().ok_or(Unpaintable::NoSharing)?;
                let list = attributes(size, frame.colour, *format, *modifier, planes);
                // SAFETY: the context is current, the list ends with EGL_NONE, and the frame keeps its descriptors open.
                let image = unsafe { sharing.import(&self.gl, &list) }?;
                let mut held = self.forget();
                held.push_front(frame);
                held.truncate(HELD);
                self.shown = Shown::Shared { image, held };
            }
            Pixels::Memory { .. } => {
                // SAFETY: the context is current.
                unsafe { self.planes.fill(&self.gl, &frame) }?;
                self.forget();
                self.shown = Shown::Memory;
            }
        }
        self.size = size;
        Ok(())
    }

    /// Lets go of every frame. [`Self::draw`] draws nothing then.
    pub fn nothing(&mut self) {
        self.forget();
    }

    fn forget(&mut self) -> VecDeque<Frame> {
        match std::mem::replace(&mut self.shown, Shown::Nothing) {
            Shown::Shared { image, held } => {
                if let Some(sharing) = &self.sharing {
                    // SAFETY: this image was made by `import` and is not used after this.
                    unsafe { (sharing.destroy)(sharing.display, image) };
                }
                held
            }
            Shown::Nothing | Shown::Memory => VecDeque::new(),
        }
    }

    /// Draws the frame into `area` of a window of this size: as large as it can be in its own shape, in the middle.
    /// What is around it stays as it was.
    pub fn draw(&self, window: (u32, u32), area: Area, turn: Turn) {
        let (program, textures, target) = match (&self.shown, &self.sharing) {
            (Shown::Shared { .. }, Some(sharing)) => {
                (sharing.program, vec![sharing.texture], EXTERNAL)
            }
            (Shown::Memory, _) => (
                self.planes.program,
                self.planes.textures.to_vec(),
                glow::TEXTURE_2D,
            ),
            _ => return,
        };
        let bytes: Vec<u8> = corners(self.size, window, area, turn)
            .iter()
            .flat_map(|number| number.to_ne_bytes())
            .collect();
        let gl = &self.gl;
        // SAFETY: the context is current, and everything named here was made in it.
        unsafe {
            for part in [
                glow::BLEND,
                glow::SCISSOR_TEST,
                glow::STENCIL_TEST,
                glow::CULL_FACE,
                glow::DEPTH_TEST,
            ] {
                gl.disable(part);
            }
            gl.viewport(0, 0, window.0.cast_signed(), window.1.cast_signed());
            gl.use_program(Some(program));
            for (unit, texture) in (0..).zip(&textures) {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(target, Some(*texture));
            }
            gl.bind_vertex_array(Some(self.corners));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STREAM_DRAW);
            if let Some(corner) = gl.get_attrib_location(program, "corner") {
                gl.enable_vertex_attrib_array(corner);
                gl.vertex_attrib_pointer_f32(corner, 4, glow::FLOAT, false, 16, 0);
                gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                gl.disable_vertex_attrib_array(corner);
            }
            // The toolkit sets what it needs again, but it does not expect our objects to be bound.
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_vertex_array(None);
            for (unit, _) in (0..).zip(&textures) {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(target, None);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.use_program(None);
        }
    }

    /// Gives everything back to the driver, while the context is still current. Without this it goes with the context.
    pub fn close(mut self) {
        self.nothing();
        let gl = &self.gl;
        // SAFETY: the context is current, and nothing here is used again.
        unsafe {
            gl.delete_vertex_array(self.corners);
            gl.delete_buffer(self.buffer);
            gl.delete_program(self.planes.program);
            for texture in self.planes.textures {
                gl.delete_texture(texture);
            }
            if let Some(sharing) = &self.sharing {
                gl.delete_program(sharing.program);
                gl.delete_texture(sharing.texture);
            }
        }
    }
}

impl Sharing {
    /// `None` when the driver lacks one of the parts. Then the processor decodes.
    ///
    /// # Safety
    /// A context is current, and `load` gives its functions.
    unsafe fn new(gl: &glow::Context, load: Load<'_>) -> Option<Self> {
        // SAFETY: the types are those in egl.h, eglext.h and glext.h, and a context is current.
        unsafe {
            let display = function::<Current>(load, c"eglGetCurrentDisplay")?();
            if display.is_null() {
                return None;
            }
            let program = program(gl, FROM_CHIP).ok()?;
            Some(Self {
                display,
                create: function(load, c"eglCreateImageKHR")?,
                destroy: function(load, c"eglDestroyImageKHR")?,
                target: function(load, c"glEGLImageTargetTexture2DOES")?,
                error: function(load, c"eglGetError")?,
                program,
                texture: texture(gl, EXTERNAL).ok()?,
            })
        }
    }

    /// # Safety
    /// The context is current, `list` ends with `EGL_NONE`, and its descriptors are open.
    unsafe fn import(&self, gl: &glow::Context, list: &[i32]) -> Result<*mut c_void, Unpaintable> {
        const LINUX_DMA_BUF: u32 = 0x3270;
        let none = std::ptr::null_mut();
        // SAFETY: see above. The driver reads the list up to its end and takes references of its own to the buffers.
        unsafe {
            let image = (self.create)(self.display, none, LINUX_DMA_BUF, none, list.as_ptr());
            if image.is_null() {
                return Err(Unpaintable::Refused((self.error)()));
            }
            gl.bind_texture(EXTERNAL, Some(self.texture));
            (self.target)(EXTERNAL, image);
            gl.bind_texture(EXTERNAL, None);
            Ok(image)
        }
    }
}

/// What `eglCreateImageKHR` wants to know about a buffer (`EGL_EXT_image_dma_buf_import` and `_modifiers`).
fn attributes(
    (width, height): (u32, u32),
    colour: Colour,
    format: u32,
    modifier: Option<u64>,
    planes: &[SharedPlane],
) -> Vec<i32> {
    const NONE: i32 = 0x3038;
    let space = match colour.matrix {
        Matrix::Bt601 => 0x327F,
        Matrix::Bt709 => 0x3280,
        Matrix::Bt2020 => 0x3281,
    };
    let range = if colour.full_range { 0x3282 } else { 0x3283 };
    let mut list = vec![0x3057, width.cast_signed(), 0x3056, height.cast_signed()];
    list.extend([0x3271, format.cast_signed(), 0x327B, space, 0x327C, range]);
    // Three names for each plane: descriptor, offset, stride. The modifier has two more, for its two halves.
    for ((plane, first), halves) in planes
        .iter()
        .zip([0x3272, 0x3275, 0x3278])
        .zip([0x3443, 0x3445, 0x3447])
    {
        list.extend([first, plane.descriptor]);
        list.extend([first + 1, plane.offset.cast_signed()]);
        list.extend([first + 2, plane.stride.cast_signed()]);
        if let Some(modifier) = modifier {
            #[allow(clippy::cast_possible_truncation, reason = "two halves of 64 bits")]
            let (low, high) = (modifier as u32, (modifier >> 32) as u32);
            list.extend([halves, low.cast_signed(), halves + 1, high.cast_signed()]);
        }
    }
    list.push(NONE);
    list
}

impl Planes {
    /// # Safety
    /// A context is current.
    unsafe fn new(gl: &glow::Context) -> Result<Self, Unpaintable> {
        // SAFETY: a context is current.
        unsafe {
            let program = program(gl, FROM_MEMORY)?;
            let make = || texture(gl, glow::TEXTURE_2D);
            let textures = [make()?, make()?, make()?];
            gl.use_program(Some(program));
            for (unit, name) in (0..).zip(["plane_y", "plane_u", "plane_v"]) {
                gl.uniform_1_i32(gl.get_uniform_location(program, name).as_ref(), unit);
            }
            gl.use_program(None);
            Ok(Self {
                light: gl.get_uniform_location(program, "light"),
                zero: gl.get_uniform_location(program, "zero"),
                program,
                textures,
                size: (0, 0),
            })
        }
    }

    /// Copies the frame into the textures.
    ///
    /// # Safety
    /// The context is current.
    unsafe fn fill(&mut self, gl: &glow::Context, frame: &Frame) -> Result<(), Unpaintable> {
        let Pixels::Memory { planes, .. } = &frame.pixels else {
            return Err(Unpaintable::Broken);
        };
        let rows: Option<Vec<&[u8]>> = (0..3).map(|n| frame.plane(n)).collect();
        let rows = rows.ok_or(Unpaintable::Broken)?;
        let same = self.size == (frame.width, frame.height);
        // SAFETY: the context is current. `Frame::plane` proved that each slice holds all of its rows.
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            for (n, bytes) in rows.into_iter().enumerate() {
                let (width, height) = frame.plane_size(n);
                let (width, height) = (width.cast_signed(), height.cast_signed());
                let stride = i32::try_from(planes[n].stride).map_err(|_| Unpaintable::Broken)?;
                let (data, red, byte) = (
                    PixelUnpackData::Slice(Some(bytes)),
                    glow::RED,
                    glow::UNSIGNED_BYTE,
                );
                gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, stride);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.textures[n]));
                if same {
                    gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, width, height, red, byte, data);
                } else {
                    let inside = glow::R8.cast_signed();
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        inside,
                        width,
                        height,
                        0,
                        red,
                        byte,
                        data,
                    );
                }
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            let (light, [y, u, v]) = to_light(frame.colour);
            gl.use_program(Some(self.program));
            gl.uniform_matrix_3_f32_slice(self.light.as_ref(), false, &light);
            gl.uniform_3_f32(self.zero.as_ref(), y, u, v);
            gl.use_program(None);
        }
        self.size = (frame.width, frame.height);
        Ok(())
    }
}

/// The matrix from YUV to RGB, column by column, and what is taken away before.
fn to_light(colour: Colour) -> ([f32; 9], [f32; 3]) {
    let (red, blue) = match colour.matrix {
        Matrix::Bt601 => (0.299, 0.114),
        Matrix::Bt709 => (0.2126, 0.0722),
        Matrix::Bt2020 => (0.2627, 0.0593),
    };
    let green = 1.0 - red - blue;
    let (bright, colours, black) = if colour.full_range {
        (1.0, 1.0, 0.0)
    } else {
        (255.0 / 219.0, 255.0 / 224.0, 16.0 / 255.0)
    };
    let (from_v, from_u) = (2.0 * (1.0 - red) * colours, 2.0 * (1.0 - blue) * colours);
    (
        [
            bright,
            bright,
            bright,
            0.0,
            -from_u * blue / green,
            from_u,
            from_v,
            -from_v * red / green,
            0.0,
        ],
        [black, 128.0 / 255.0, 128.0 / 255.0],
    )
}

/// # Safety
/// A context is current.
unsafe fn texture(gl: &glow::Context, target: u32) -> Result<glow::Texture, Unpaintable> {
    // SAFETY: a context is current.
    unsafe {
        let texture = gl.create_texture().map_err(Unpaintable::Driver)?;
        gl.bind_texture(target, Some(texture));
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(target, name, value.cast_signed());
        }
        gl.bind_texture(target, None);
        Ok(texture)
    }
}

/// # Safety
/// A context is current.
unsafe fn program(gl: &glow::Context, colours: &str) -> Result<glow::Program, Unpaintable> {
    // SAFETY: a context is current.
    unsafe {
        let program = gl.create_program().map_err(Unpaintable::Driver)?;
        for (kind, text) in [
            (glow::VERTEX_SHADER, CORNERS),
            (glow::FRAGMENT_SHADER, colours),
        ] {
            let shader = gl.create_shader(kind).map_err(Unpaintable::Driver)?;
            gl.shader_source(shader, text);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                let why = gl.get_shader_info_log(shader);
                gl.delete_shader(shader);
                gl.delete_program(program);
                return Err(Unpaintable::Driver(why));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if gl.get_program_link_status(program) {
            Ok(program)
        } else {
            let why = gl.get_program_info_log(program);
            gl.delete_program(program);
            Err(Unpaintable::Driver(why))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Colour = Colour {
        matrix: Matrix::Bt709,
        full_range: false,
    };

    #[test]
    fn a_buffer_of_the_chip_is_described_with_what_the_decoder_said() {
        let plane = |offset| SharedPlane {
            descriptor: 7,
            offset,
            stride: 2048,
        };
        let nv12 = u32::from_le_bytes(*b"NV12");
        let planes = [plane(0), plane(2048 * 1088)];
        let list = attributes((1920, 1080), HD, nv12, Some(0x0100_0000_0000_0002), &planes);
        let value = |name| {
            let at = list.chunks(2).position(|pair| pair[0] == name);
            at.map(|at| list[at * 2 + 1])
        };
        assert_eq!((value(0x3057), value(0x3056)), (Some(1920), Some(1080)));
        assert_eq!(value(0x3271), Some(nv12.cast_signed()));
        assert_eq!((value(0x327B), value(0x327C)), (Some(0x3280), Some(0x3283)));
        assert_eq!((value(0x3272), value(0x3274)), (Some(7), Some(2048)));
        assert_eq!(value(0x3276), Some(2048 * 1088), "the second plane");
        assert_eq!((value(0x3445), value(0x3446)), (Some(2), Some(0x0100_0000)));
        assert_eq!(value(0x3278), None, "no third plane");
        assert_eq!(list.last(), Some(&0x3038));
        let without = attributes((1920, 1080), HD, nv12, None, &planes);
        assert!(!without.contains(&0x3443), "nobody named a modifier");
    }

    #[test]
    fn white_is_white_and_black_is_black_in_every_matrix() {
        for matrix in [Matrix::Bt601, Matrix::Bt709, Matrix::Bt2020] {
            let (light, zero) = to_light(Colour {
                matrix,
                full_range: false,
            });
            for (y, expected) in [(16.0, 0.0), (235.0, 1.0)] {
                let grey = [y / 255.0 - zero[0], 0.0, 0.0];
                for row in 0..3 {
                    let sum: f32 = (0..3).map(|n| light[n * 3 + row] * grey[n]).sum();
                    assert!((sum - expected).abs() < 0.001, "{matrix:?} {y}: {sum}");
                }
            }
        }
    }
}
