//! Draws the ground with OpenGL ES 3, into whatever is bound: the window, before Slint draws its own items.
#![allow(
    unsafe_code,
    reason = "OpenGL is C. Every call below needs the context that was current in `new`, and the painter cannot leave its thread"
)]

use std::{
    collections::HashMap,
    ffi::{CStr, c_void},
};

use glow::{HasContext, PixelUnpackData};
use image::RgbImage;

use super::{Drawing, File, Got, Paint, Piece, Shape, Want};

/// So many bytes of pictures stay with the graphics chip, also when no page shows them now. The light goes back and forth
/// between a few of them, and he goes back and forth between pages.
const MOST: usize = 128 << 20;

const CORNERS: &str = "#version 300 es
uniform vec2 window; uniform int turned; in vec2 corner; out highp vec2 place;
void main() {
  // Turned a quarter clockwise, the top of what is drawn lies along the right side of the window.
  place = corner; vec2 at = turned == 1 ? vec2(window.x - corner.y, corner.x) : corner;
  gl_Position = vec4(at.x / window.x * 2.0 - 1.0, 1.0 - at.y / window.y * 2.0, 0.0, 1.0);
}";

/// Every edge is soft by itself: a pixel gets as much of a piece as lies in it. That needs no help from the window, whose
/// surface may have no samples to spare.
const COLOURS: &str = "#version 300 es
precision highp float;
uniform vec3 edges[8]; uniform int kind; uniform sampler2D picture; uniform vec4 lies; uniform vec4 box;
uniform float reach; uniform vec3 plain; uniform float bright; uniform float strength; uniform vec2 ends;
in vec2 place; out vec4 colour;
float between(vec3 a, vec3 b) {
  return max(0.0, clamp(dot(a.xy, place) + a.z + 0.5, 0.0, 1.0) + clamp(dot(b.xy, place) + b.z + 0.5, 0.0, 1.0) - 1.0);
}
float chance(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5; }
void main() {
  float a = strength;
  for (int i = 0; i < 8; i += 2) a *= between(edges[i], edges[i + 1]);
  vec3 c = plain; float noise = 0.0;
  if (kind == 0) {
    // A panel may be wider than its picture. Beyond that is the ground, and not its last colour once more.
    vec2 from = place - lies.xy; vec2 left = 1.0 / lies.zw - from;
    vec2 there = clamp(min(from, left) + 1.0, 0.0, 1.0);
    c = texture(picture, from * lies.zw, -0.5).rgb * bright; a *= there.x * there.y;
  }
  else if (kind == 1) {
    vec2 away = max(max(box.xy - place, place - box.zw), 0.0);
    float falls = max(0.0, 1.0 - length(away) / reach);
    c = texture(picture, (place - lies.xy) * lies.zw).rgb; a *= falls * falls; noise = chance(gl_FragCoord.xy) / 255.0;
  } else if (kind == 3) {
    float at = (place.y - ends.x) / max(ends.y - ends.x, 1.0);
    a *= clamp(min(at, 1.0 - at) / 0.18, 0.0, 1.0);
  }
  colour = vec4(max(c * a + (a > 0.0 ? noise : 0.0), 0.0), a);
}";

struct Texture {
    texture: glow::Texture,
    width: u32,
    height: u32,
    /// As much as the file has. Asking again would bring nothing more.
    whole: bool,
    /// The drawing that used it last.
    used: u64,
}

impl Texture {
    /// With the smaller copies of itself that the driver makes.
    const fn bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4 / 3 * 4
    }
}

/// Where the numbers of a piece go.
struct Places {
    window: Option<glow::UniformLocation>,
    turned: Option<glow::UniformLocation>,
    edges: Option<glow::UniformLocation>,
    kind: Option<glow::UniformLocation>,
    lies: Option<glow::UniformLocation>,
    box_: Option<glow::UniformLocation>,
    reach: Option<glow::UniformLocation>,
    plain: Option<glow::UniformLocation>,
    bright: Option<glow::UniformLocation>,
    strength: Option<glow::UniformLocation>,
    ends: Option<glow::UniformLocation>,
}

/// It belongs to the thread and the context it was made with.
pub(crate) struct Painter {
    gl: glow::Context,
    program: glow::Program,
    places: Places,
    corner: u32,
    corners: glow::VertexArray,
    buffer: glow::Buffer,
    textures: HashMap<File, Option<Texture>>,
    drawings: u64,
}

impl std::fmt::Debug for Painter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Painter")
            .field("textures", &self.textures.len())
            .finish_non_exhaustive()
    }
}

/// A graphics chip counts in single precision.
#[allow(clippy::cast_possible_truncation)]
const fn single(value: f64) -> f32 {
    value as f32
}

impl Painter {
    /// `load` gives the functions of OpenGL by their names. The context must be current now, and in every later call.
    ///
    /// # Errors
    /// What the driver says against it.
    pub fn new(load: &dyn Fn(&CStr) -> *const c_void) -> Result<Self, String> {
        // SAFETY: a context is current, so says the caller, and `load` gives its functions.
        unsafe {
            let gl = glow::Context::from_loader_function_cstr(|name| load(name));
            let program = program(&gl)?;
            let place = |name: &str| gl.get_uniform_location(program, name);
            let places = Places {
                window: place("window"),
                turned: place("turned"),
                edges: place("edges[0]"),
                kind: place("kind"),
                lies: place("lies"),
                box_: place("box"),
                reach: place("reach"),
                plain: place("plain"),
                bright: place("bright"),
                strength: place("strength"),
                ends: place("ends"),
            };
            let corner = gl
                .get_attrib_location(program, "corner")
                .ok_or("the driver lost the corners")?;
            Ok(Self {
                corners: gl.create_vertex_array()?,
                buffer: gl.create_buffer()?,
                gl,
                program,
                places,
                corner,
                textures: HashMap::new(),
                drawings: 0,
            })
        }
    }

    /// Whether a picture still has to be read. One that could not be read is not asked for again.
    pub fn misses(&self, want: &Want) -> bool {
        match self.textures.get(&want.file) {
            None => true,
            Some(None) => false,
            Some(Some(has)) => !has.whole && has.width < want.width,
        }
    }

    /// Gives a picture to the graphics chip.
    pub fn keep(&mut self, got: Got) {
        let Got { want, picture } = got;
        let texture = picture.and_then(|picture| {
            // SAFETY: the context is current.
            unsafe { texture(&self.gl, &picture) }
                .inspect_err(|error| tracing::warn!(error, "a picture does not fit"))
                .ok()
                .map(|texture| Texture {
                    texture,
                    width: picture.width(),
                    height: picture.height(),
                    whole: picture.width() != want.width,
                    used: self.drawings,
                })
        });
        if let Some(Some(old)) = self.textures.insert(want.file, texture) {
            // SAFETY: the context is current, and nothing knows this texture any more.
            unsafe { self.gl.delete_texture(old.texture) };
        }
        self.make_room();
    }

    /// Lets go of what was not drawn for the longest time.
    fn make_room(&mut self) {
        loop {
            let held = self
                .textures
                .values()
                .flatten()
                .map(Texture::bytes)
                .sum::<usize>();
            let oldest = self
                .textures
                .iter()
                .filter_map(|(file, texture)| Some((texture.as_ref()?.used, file)))
                .filter(|(used, _)| used + 1 < self.drawings)
                .min_by_key(|(used, _)| *used)
                .map(|(_, file)| file.clone());
            let Some(file) = oldest.filter(|_| held > MOST) else {
                return;
            };
            if let Some(Some(old)) = self.textures.remove(&file) {
                // SAFETY: the context is current, and nothing knows this texture any more.
                unsafe { self.gl.delete_texture(old.texture) };
            }
        }
    }

    /// Draws over what is there. `window` is its size in pixels, and `pixels` how many of them one px has.
    pub fn draw(&mut self, drawing: &Drawing, window: (u32, u32), pixels: f64) {
        self.drawings += 1;
        #[allow(clippy::cast_possible_truncation)] // Inside the window.
        let whole = |v: f64| {
            let high = if drawing.turned { window.0 } else { window.1 };
            (v * pixels).round().clamp(0.0, f64::from(high)) as i32
        };
        let (from, to) = (whole(drawing.from), whole(drawing.to));
        if to <= from || drawing.pieces.is_empty() {
            return;
        }
        let (width, height) = (window.0.cast_signed(), window.1.cast_signed());
        // SAFETY: the context is current, and everything named here was made in it.
        unsafe {
            let gl = &self.gl;
            for part in [glow::STENCIL_TEST, glow::CULL_FACE, glow::DEPTH_TEST] {
                gl.disable(part);
            }
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.enable(glow::SCISSOR_TEST);
            if drawing.turned {
                gl.scissor(width - to, 0, to - from, height);
            } else {
                gl.scissor(0, height - to, width, to - from);
            }
            gl.viewport(0, 0, width, height);
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            #[allow(clippy::cast_precision_loss)] // No window has millions of pixels in a row.
            gl.uniform_2_f32(
                self.places.window.as_ref(),
                window.0 as f32,
                window.1 as f32,
            );
            gl.uniform_1_i32(self.places.turned.as_ref(), i32::from(drawing.turned));
            gl.bind_vertex_array(Some(self.corners));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.enable_vertex_attrib_array(self.corner);
            gl.vertex_attrib_pointer_f32(self.corner, 2, glow::FLOAT, false, 8, 0);
        }
        for piece in &drawing.pieces {
            self.piece(piece, pixels);
        }
        // SAFETY: as above. Slint sets what it needs again, but it does not expect our objects to be bound.
        unsafe {
            let gl = &self.gl;
            gl.disable_vertex_attrib_array(self.corner);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_vertex_array(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.use_program(None);
            gl.disable(glow::SCISSOR_TEST);
        }
    }

    /// The picture, or its colours as long as it is not there.
    fn there(&mut self, file: &File) -> Option<(glow::Texture, f64)> {
        let texture = self.textures.get_mut(file)?.as_mut()?;
        texture.used = self.drawings;
        let shape = f64::from(texture.height) / f64::from(texture.width);
        Some((texture.texture, shape))
    }

    fn piece(&mut self, piece: &Piece, pixels: f64) {
        let Piece {
            shape,
            within,
            paint,
            strength,
        } = piece;
        if *strength < 0.002 || shape.is_empty() || within.is_some_and(|within| within.is_empty()) {
            return;
        }
        // The kind, the picture, and where all of it lies: left, top, width and height in px.
        let (kind, texture, lies) = match paint {
            Paint::Picture {
                file, until, lies, ..
            } => {
                let there = self.there(file);
                // The small file has the shape of its picture, but only roughly.
                let there = there.or_else(|| {
                    let colours = self.there(until.as_ref()?)?;
                    Some((colours.0, 9.0 / 16.0))
                });
                let Some((texture, high)) = there else {
                    return;
                };
                let lies = [lies.left, lies.top, lies.width, lies.width * high];
                (0, Some(texture), lies)
            }
            Paint::Glow {
                file,
                around,
                reach,
            } => {
                let Some((texture, _)) = self.there(file) else {
                    return;
                };
                let wide = |size: f64| 2.0f64.mul_add(*reach, size);
                let lies = [
                    around.x - reach,
                    around.y - reach,
                    wide(around.width),
                    wide(around.height),
                ];
                (1, Some(texture), lies)
            }
            Paint::Plain(_) => (2, None, [0.0, 0.0, 1.0, 1.0]),
            Paint::Bead(_) => (3, None, [0.0, 0.0, 1.0, 1.0]),
        };
        let p = |v: f64| single(v * pixels);
        let edges: Vec<f32> = shape
            .edges(pixels)
            .into_iter()
            .chain(within.map_or([[0.0, 0.0, 1e6]; 4], |within| within.edges(pixels)))
            .flatten()
            .collect();
        let corners = around(shape, pixels);
        let (gl, places) = (&self.gl, &self.places);
        // SAFETY: the context is current, `draw` bound everything that is used here, and `edges` has eight times three
        // numbers.
        unsafe {
            gl.uniform_1_i32(places.kind.as_ref(), kind);
            gl.uniform_3_f32_slice(places.edges.as_ref(), &edges);
            gl.uniform_1_f32(places.strength.as_ref(), single(*strength));
            if let Some(texture) = texture {
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                let [left, top, width, height] = lies;
                gl.uniform_4_f32(
                    places.lies.as_ref(),
                    p(left),
                    p(top),
                    1.0 / p(width),
                    1.0 / p(height),
                );
            }
            match paint {
                Paint::Picture { bright, .. } => {
                    gl.uniform_1_f32(places.bright.as_ref(), single(*bright));
                }
                Paint::Glow { around, reach, .. } => {
                    let (right, end) = (around.x + around.width, around.y + around.height);
                    gl.uniform_4_f32(
                        places.box_.as_ref(),
                        p(around.x),
                        p(around.y),
                        p(right),
                        p(end),
                    );
                    gl.uniform_1_f32(places.reach.as_ref(), p(*reach));
                }
                Paint::Plain([r, g, b]) | Paint::Bead([r, g, b]) => {
                    gl.uniform_3_f32(places.plain.as_ref(), *r, *g, *b);
                    gl.uniform_2_f32(places.ends.as_ref(), p(shape.top), p(shape.end));
                }
            }
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &corners, glow::STREAM_DRAW);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    /// Gives everything back to the driver, while the context is still current.
    pub fn close(self) {
        // SAFETY: the context is current, and nothing here is used again.
        unsafe {
            self.gl.delete_vertex_array(self.corners);
            self.gl.delete_buffer(self.buffer);
            self.gl.delete_program(self.program);
            for texture in self.textures.values().flatten() {
                self.gl.delete_texture(texture.texture);
            }
        }
    }
}

/// The box around a piece in pixels, one pixel larger on every side: there its edges end.
fn around(shape: &Shape, pixels: f64) -> Vec<u8> {
    let [left, top, right, end] = shape.bounds().map(|v| v * pixels);
    let (left, top) = (left.floor() - 1.0, top.floor() - 1.0);
    let (right, end) = (right.ceil() + 1.0, end.ceil() + 1.0);
    [left, top, right, top, left, end, right, end]
        .into_iter()
        .flat_map(|v| single(v).to_ne_bytes())
        .collect()
}

/// # Safety
/// The context is current.
unsafe fn texture(gl: &glow::Context, picture: &RgbImage) -> Result<glow::Texture, String> {
    let (width, height) = (
        picture.width().cast_signed(),
        picture.height().cast_signed(),
    );
    // SAFETY: the context is current, and the picture has three bytes for each of its pixels.
    unsafe {
        let texture = gl.create_texture()?;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGB8.cast_signed(),
            width,
            height,
            0,
            glow::RGB,
            glow::UNSIGNED_BYTE,
            PixelUnpackData::Slice(Some(picture.as_raw().as_slice())),
        );
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value.cast_signed());
        }
        gl.generate_mipmap(glow::TEXTURE_2D);
        gl.bind_texture(glow::TEXTURE_2D, None);
        Ok(texture)
    }
}

/// # Safety
/// A context is current.
unsafe fn program(gl: &glow::Context) -> Result<glow::Program, String> {
    // SAFETY: a context is current.
    unsafe {
        let program = gl.create_program()?;
        for (kind, text) in [
            (glow::VERTEX_SHADER, CORNERS),
            (glow::FRAGMENT_SHADER, COLOURS),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, text);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if gl.get_program_link_status(program) {
            Ok(program)
        } else {
            Err(gl.get_program_info_log(program))
        }
    }
}
