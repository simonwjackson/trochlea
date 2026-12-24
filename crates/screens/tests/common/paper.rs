//! A window without a screen: the real drawing of the app, with a graphics driver that needs no chip, and a clock that only
//! moves when a test says so.
#![allow(unsafe_code)]

use std::{
    cell::{Cell, RefCell},
    ffi::{CStr, c_void},
    num::NonZeroU32,
    rc::{Rc, Weak},
    time::Duration,
};

use i_slint_core::{
    input::{TouchHistory, TouchPhase},
    lengths::LogicalPoint,
    platform::InternalEvent,
};
use image::RgbaImage;
use khronos_egl as egl;
use slint::{
    LogicalPosition, LogicalSize, PhysicalSize, PlatformError,
    platform::{
        Key, Platform, PointerEventButton, Renderer, WindowAdapter, WindowEvent, WindowProperties,
        femtovg_renderer::{FemtoVGRenderer, OpenGLInterface},
        set_platform, update_timers_and_animations,
    },
};

type Egl = egl::DynamicInstance<egl::EGL1_5>;

struct Context {
    egl: Egl,
    display: egl::Display,
    surface: egl::Surface,
    context: egl::Context,
}

impl Context {
    /// `EGL_PLATFORM=surfaceless` makes the driver happy without a screen.
    fn new() -> Self {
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
            egl::PBUFFER_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::STENCIL_SIZE,
            8,
            egl::NONE,
        ];
        let config = egl.choose_first_config(display, &wanted).unwrap().unwrap();
        let size = [egl::WIDTH, 16, egl::HEIGHT, 16, egl::NONE];
        let surface = egl.create_pbuffer_surface(display, config, &size).unwrap();
        let version = [egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE];
        let context = egl.create_context(display, config, None, &version).unwrap();
        // The renderer asks for the version as soon as it is made.
        let both = Some(surface);
        egl.make_current(display, both, both, Some(context))
            .unwrap();
        Self {
            egl,
            display,
            surface,
            context,
        }
    }
}

type Failed = Box<dyn std::error::Error + Send + Sync>;

// SAFETY: every address comes from the driver itself.
unsafe impl OpenGLInterface for Context {
    fn ensure_current(&self) -> Result<(), Failed> {
        let surface = Some(self.surface);
        Ok(self
            .egl
            .make_current(self.display, surface, surface, Some(self.context))?)
    }

    fn swap_buffers(&self) -> Result<(), Failed> {
        Ok(())
    }

    fn resize(&self, _: NonZeroU32, _: NonZeroU32) -> Result<(), Failed> {
        Ok(())
    }

    fn get_proc_address(&self, name: &CStr) -> *const c_void {
        name.to_str()
            .ok()
            .and_then(|name| self.egl.get_proc_address(name))
            .map_or(std::ptr::null(), |function| function as *const c_void)
    }
}

struct Paper {
    window: slint::Window,
    renderer: FemtoVGRenderer,
    size: Cell<PhysicalSize>,
}

impl WindowAdapter for Paper {
    fn window(&self) -> &slint::Window {
        &self.window
    }

    fn size(&self) -> PhysicalSize {
        self.size.get()
    }

    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }

    fn update_window_properties(&self, _: WindowProperties<'_>) {}
}

struct Desk {
    papers: Rc<RefCell<Vec<Rc<Paper>>>>,
    clock: Rc<Cell<Duration>>,
}

impl Platform for Desk {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let renderer = FemtoVGRenderer::new(Context::new())?;
        let paper = Rc::new_cyclic(|weak: &Weak<Paper>| Paper {
            window: slint::Window::new(weak.clone()),
            renderer,
            size: Cell::new(PhysicalSize::new(16, 16)),
        });
        self.papers.borrow_mut().push(paper.clone());
        Ok(paper)
    }

    fn duration_since_start(&self) -> Duration {
        self.clock.get()
    }
}

/// The hands and the eyes of a test.
pub struct Hands {
    papers: Rc<RefCell<Vec<Rc<Paper>>>>,
    clock: Rc<Cell<Duration>>,
}

impl Hands {
    /// Once for each test, before the window is made.
    pub fn new() -> Self {
        let papers = Rc::default();
        let clock = Rc::new(Cell::new(Duration::from_secs(1)));
        let desk = Desk {
            papers: Rc::clone(&papers),
            clock: clock.clone(),
        };
        set_platform(Box::new(desk)).expect("each test has a thread of its own");
        Self { papers, clock }
    }

    /// How much time passed since the test began.
    pub fn clock(&self) -> Rc<Cell<Duration>> {
        self.clock.clone()
    }

    fn paper(&self) -> Rc<Paper> {
        self.papers.borrow().last().expect("a window").clone()
    }

    fn event(&self, event: WindowEvent) {
        self.paper().window.dispatch_event(event);
    }

    /// Makes the window as large as this, with so many pixels for each px.
    pub fn resize(&self, width: f32, height: f32, pixels: f32) {
        let paper = self.paper();
        paper
            .size
            .set(LogicalSize::new(width, height).to_physical(pixels));
        self.event(WindowEvent::ScaleFactorChanged {
            scale_factor: pixels,
        });
        self.event(WindowEvent::Resized {
            size: LogicalSize::new(width, height),
        });
        self.settle();
    }

    /// Lets time pass, a sixtieth of a second at a time.
    pub fn wait(&self, time: Duration) {
        let end = self.clock.get() + time;
        while self.clock.get() < end {
            self.clock
                .set((self.clock.get() + Duration::from_micros(16_667)).min(end));
            update_timers_and_animations();
        }
    }

    /// Until nothing moves any more.
    pub fn settle(&self) {
        self.wait(Duration::from_millis(600));
    }

    pub fn move_to(&self, x: f32, y: f32) {
        self.event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
        update_timers_and_animations();
    }

    pub fn press(&self, x: f32, y: f32) {
        self.move_to(x, y);
        self.event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
        update_timers_and_animations();
    }

    pub fn release(&self, x: f32, y: f32) {
        self.event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
        update_timers_and_animations();
    }

    /// A real finger, as the window system reports it. It has no place before it touches, and none after it.
    fn finger(&self, x: f32, y: f32, phase: TouchPhase) {
        self.event(WindowEvent::internal(InternalEvent::Touch {
            id: 0,
            position: LogicalPoint::new(x, y),
            phase,
            event_time: None,
            history: TouchHistory::default(),
        }));
        update_timers_and_animations();
    }

    /// A finger goes down here, moves by so much in this time, and goes up again.
    pub fn sweep(&self, from: (f32, f32), by: (f32, f32), time: Duration) {
        const STEPS: u8 = 6;
        self.finger(from.0, from.1, TouchPhase::Started);
        for step in 1..=STEPS {
            self.wait(time / u32::from(STEPS));
            let part = f32::from(step) / f32::from(STEPS);
            self.finger(
                from.0 + by.0 * part,
                from.1 + by.1 * part,
                TouchPhase::Moved,
            );
        }
        self.finger(from.0 + by.0, from.1 + by.1, TouchPhase::Ended);
        self.settle();
    }

    /// The same with the mouse.
    pub fn drag(&self, from: (f32, f32), by: (f32, f32), time: Duration) {
        self.press(from.0, from.1);
        self.wait(time / 2);
        self.move_to(from.0 + by.0 / 2.0, from.1 + by.1 / 2.0);
        self.wait(time / 2);
        self.move_to(from.0 + by.0, from.1 + by.1);
        self.release(from.0 + by.0, from.1 + by.1);
        self.settle();
    }

    pub fn tap(&self, x: f32, y: f32) {
        self.sweep((x, y), (0.0, 0.0), Duration::from_millis(60));
    }

    pub fn click(&self, x: f32, y: f32) {
        self.press(x, y);
        self.release(x, y);
        self.settle();
    }

    pub fn scroll(&self, x: f32, y: f32, by: f32) {
        self.event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(x, y),
            delta_x: 0.0,
            delta_y: -by,
        });
        self.settle();
    }

    pub fn key(&self, key: Key) {
        self.write(char::from(key).to_string().as_str());
    }

    pub fn write(&self, text: &str) {
        for letter in text.chars() {
            let text: slint::SharedString = letter.to_string().into();
            self.event(WindowEvent::KeyPressed { text: text.clone() });
            self.event(WindowEvent::KeyReleased { text });
        }
        self.settle();
    }

    /// What he sees now.
    pub fn look(&self) -> RgbaImage {
        update_timers_and_animations();
        let pixels = self.paper().window.take_snapshot().unwrap();
        RgbaImage::from_raw(pixels.width(), pixels.height(), pixels.as_bytes().to_vec()).unwrap()
    }
}
