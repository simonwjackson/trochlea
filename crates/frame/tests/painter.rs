//! Draws into memory with a graphics driver that needs no chip and no screen, and looks at the pixels.
#![allow(unsafe_code, clippy::unwrap_used, clippy::expect_used)]

use std::ffi::c_void;

use glow::HasContext;
use khronos_egl as egl;
use trochlea_frame::{
    Area, Colour, Frame, Frames, Matrix, Painter, Pixels, Plane, SharedPlane, Turn, Unpaintable,
};

type Egl = egl::DynamicInstance<egl::EGL1_5>;

/// A context without a window. `EGL_PLATFORM=surfaceless` makes the driver happy with that.
fn context() -> Egl {
    // SAFETY: the library of the system's graphics driver.
    let egl = unsafe { Egl::load_required() }
        .expect("libEGL is missing: run the tests with `nix develop` or `nix build`");
    // SAFETY: the default display.
    let display = unsafe { egl.get_display(egl::DEFAULT_DISPLAY) }.unwrap();
    egl.initialize(display).unwrap();
    egl.bind_api(egl::OPENGL_ES_API).unwrap();
    let wanted = [
        egl::RENDERABLE_TYPE,
        egl::OPENGL_ES3_BIT,
        egl::SURFACE_TYPE,
        0,
        egl::NONE,
    ];
    let config = egl.choose_first_config(display, &wanted).unwrap().unwrap();
    let version = [egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE];
    let context = egl.create_context(display, config, None, &version).unwrap();
    egl.make_current(display, None, None, Some(context))
        .unwrap();
    egl
}

fn load(egl: &Egl, name: &std::ffi::CStr) -> *const c_void {
    egl.get_proc_address(name.to_str().unwrap())
        .map_or(std::ptr::null(), |function| function as *const c_void)
}

/// Eight by four: the left half in one colour, the right half in another one, the first row white.
fn two_halves(left: [u8; 3], right: [u8; 3], colour: Colour) -> Frame {
    const STRIDE: usize = 10; // wider than the picture, as decoders like it
    let (width, height) = (8, 4);
    let mut bytes = vec![0; STRIDE * height + 2 * STRIDE / 2 * height / 2];
    for y in 0..height {
        for x in 0..width {
            let side = if x < width / 2 { left } else { right };
            bytes[y * STRIDE + x] = if y == 0 { 235 } else { side[0] };
        }
    }
    let half = STRIDE / 2;
    let starts = [STRIDE * height, STRIDE * height + half * height / 2];
    for (n, start) in starts.into_iter().enumerate() {
        for y in 0..height / 2 {
            for x in 0..width / 2 {
                let side = if x < width / 4 { left } else { right };
                bytes[start + y * half + x] = side[n + 1];
            }
        }
    }
    let planes = [(0, STRIDE), (starts[0], half), (starts[1], half)];
    Frame {
        width: 8,
        height: 4,
        colour,
        pixels: Pixels::Memory {
            bytes: Box::new(bytes),
            planes: planes.map(|(offset, stride)| Plane { offset, stride }),
        },
        at_ms: 0,
    }
}

const WINDOW: (u32, u32) = (160, 160);
const FULL: Area = Area {
    x: 0.0,
    y: 0.0,
    width: 160.0,
    height: 160.0,
};

struct Canvas(glow::Context);

impl Canvas {
    fn new(egl: &Egl) -> Self {
        // SAFETY: the context is current.
        unsafe {
            let gl = glow::Context::from_loader_function_cstr(|name| load(egl, name));
            let (texture, into) = (
                gl.create_texture().unwrap(),
                gl.create_framebuffer().unwrap(),
            );
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, 160, 160);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(into));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );
            assert_eq!(
                gl.check_framebuffer_status(glow::FRAMEBUFFER),
                glow::FRAMEBUFFER_COMPLETE
            );
            Self(gl)
        }
    }

    fn clear(&self) {
        // SAFETY: the context is current.
        unsafe {
            self.0.clear_color(0.0, 0.0, 0.0, 1.0);
            self.0.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    /// The colour at a place that counts from the top left, as a window does.
    fn at(&self, x: i32, y: i32) -> [u8; 3] {
        let mut pixel = [0; 4];
        // SAFETY: the context is current, and one pixel has four bytes.
        unsafe {
            assert_eq!(self.0.get_error(), glow::NO_ERROR);
            let into = glow::PixelPackData::Slice(Some(&mut pixel));
            self.0
                .read_pixels(x, 159 - y, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, into);
        }
        [pixel[0], pixel[1], pixel[2]]
    }
}

fn near(seen: [u8; 3], expected: [u8; 3]) -> bool {
    (seen.iter().zip(expected)).all(|(seen, expected)| seen.abs_diff(expected) <= 6)
}

const HD: Colour = Colour {
    matrix: Matrix::Bt709,
    full_range: false,
};
const RED: [u8; 3] = [63, 102, 240];
const BLUE: [u8; 3] = [32, 240, 118];

/// One test, because a context belongs to one thread.
#[test]
fn a_frame_from_the_processor_gets_on_the_screen_as_it_is() {
    let egl = context();
    let canvas = Canvas::new(&egl);
    let mut painter = Painter::new(&|name| load(&egl, name)).unwrap();

    canvas.clear();
    painter.draw(WINDOW, FULL, Turn::Upright);
    assert_eq!(canvas.at(80, 80), [0; 3], "nothing to draw yet");

    painter.show(two_halves(RED, BLUE, HD)).unwrap();
    painter.draw(WINDOW, FULL, Turn::Upright);
    assert_eq!(painter.size(), Some((8, 4)));
    // 160 wide and 80 high, in the middle.
    let looks = |x, y, expected: [u8; 3], what: &str| {
        let seen = canvas.at(x, y);
        assert!(
            near(seen, expected),
            "{what}: {seen:?} and not {expected:?}"
        );
    };
    looks(20, 100, [255, 0, 0], "red on the left");
    looks(140, 100, [0, 0, 255], "blue on the right");
    looks(80, 20, [0, 0, 0], "a bar above");
    looks(80, 140, [0, 0, 0], "a bar below");
    let top = canvas.at(20, 45);
    assert!(top[1] > 100, "the bright row is at the top: {top:?}");

    canvas.clear();
    painter.draw(WINDOW, FULL, Turn::Right);
    looks(80, 20, [255, 0, 0], "turned: its left side is at the top");
    looks(
        80,
        140,
        [0, 0, 255],
        "turned: its right side is at the foot",
    );
    looks(20, 80, [0, 0, 0], "turned: a bar at the left");

    let sd = Colour {
        matrix: Matrix::Bt601,
        full_range: false,
    };
    painter
        .show(two_halves([81, 90, 240], [41, 240, 110], sd))
        .unwrap();
    painter.draw(WINDOW, FULL, Turn::Upright);
    looks(20, 100, [255, 0, 0], "the red of small video");
    looks(140, 100, [0, 0, 255], "the blue of small video");

    a_buffer_that_the_driver_refuses_is_named(&mut painter);
    painter.draw(WINDOW, FULL, Turn::Upright);
    looks(20, 100, [255, 0, 0], "and the frame before it stays");

    let frames = Frames::new(|| ());
    frames.nothing();
    painter.follow(&frames).unwrap();
    canvas.clear();
    painter.draw(WINDOW, FULL, Turn::Upright);
    looks(20, 100, [0, 0, 0], "the picture is gone");
    painter.close();
}

fn a_buffer_that_the_driver_refuses_is_named(painter: &mut Painter) {
    let frames = Frames::new(|| ());
    frames.show(Frame {
        width: 8,
        height: 4,
        colour: HD,
        pixels: Pixels::Shared {
            format: u32::from_le_bytes(*b"NV12"),
            modifier: None,
            planes: vec![
                SharedPlane {
                    descriptor: -1,
                    offset: 0,
                    stride: 8,
                };
                2
            ],
            keeps: Box::new(()),
        },
        at_ms: 0,
    });
    let why = painter.follow(&frames).unwrap_err();
    assert!(
        matches!(why, Unpaintable::NoSharing | Unpaintable::Refused(_)),
        "{why:?}"
    );
    assert!(frames.take_cannot_paint(), "the player hears of it");
}
