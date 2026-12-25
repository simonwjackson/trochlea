//! What lies on the ground now, and how it gets there. Slint calls it before it draws its own items.
//!
//! Slint and the ground share one clock, `Moving` in `ui/tokens.slint`. So a picture and its title never part on their way.

mod film;
mod page;
mod shot;

use std::{cell::RefCell, collections::VecDeque, fmt, rc::Rc};

use slint::{ComponentHandle, GraphicsAPI, RenderingState, SetRenderingNotifierError};
use trochlea_frame::Frames;

pub(crate) use film::{Film, Slice, Strip, file};
pub(crate) use page::{At, Ground, Look, Movement, Pane, Still};
pub(crate) use shot::{Files, Shot, Shots};

use crate::{
    ground::{Album, Drawing, Lies, Painter, Want},
    pieces::Rect,
    ui,
};

/// So many pictures go to the graphics chip in one frame. More would make the frame late while something moves.
const AT_ONCE: usize = 3;

#[derive(Debug, Default)]
pub(crate) enum Scene {
    /// Only words.
    #[default]
    Bare,
    /// The picture beside a list, or in it.
    Shots(Box<Shots>),
    /// The first page.
    Page(Box<Ground>),
    /// A video is open.
    Film(Box<Film>),
}

/// What is seen of a picture in its panel. Its light starts there: a picture may be smaller than its panel, and then dark
/// lies between the two. `high`: its height as a part of its width.
fn seen_of(panel: Rect, lies: Lies, high: f64) -> Rect {
    let (x, y) = (panel.x.max(lies.left), panel.y.max(lies.top));
    let right = (panel.x + panel.width).min(lies.left + lies.width);
    let end = (panel.y + panel.height).min(lies.top + lies.width * high);
    Rect {
        x,
        y,
        width: (right - x).max(0.0),
        height: (end - y).max(0.0),
    }
}

/// How far the movement is, and how far the page is rolled.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    /// In ms from the start of the movement.
    pub past: f64,
    /// In px.
    pub rolled: f64,
    /// How much of the controls over a video is there, from 0 to 1.
    pub controls: f64,
}

pub(crate) struct Stage {
    pub scene: Scene,
    album: Album,
    painter: Option<Painter>,
    /// Read, and not yet with the graphics chip.
    waits: VecDeque<crate::ground::Got>,
    /// Where the player puts the frames of the video, and what draws them.
    frames: Frames,
    projector: Option<trochlea_frame::Painter>,
    /// Whose frame the projector holds, and how large that is.
    held: Option<u32>,
    pub shape: Option<(u32, u32)>,
    /// Something new is on the ground, so a picture may be missing.
    looks: bool,
    /// How often the window was drawn.
    pub drawn: u64,
    /// The next drawing says that it was there: until then nobody sees the window.
    pub calls: bool,
}

impl fmt::Debug for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stage")
            .field("scene", &self.scene)
            .finish_non_exhaustive()
    }
}

impl Stage {
    /// Lies under everything in this window from now on.
    pub fn under(app: &ui::App) -> Result<Rc<RefCell<Self>>, SetRenderingNotifierError> {
        let wake = |app: &ui::App| {
            let weak = app.as_weak();
            move || {
                // An error means that the window is gone.
                let _ = weak.upgrade_in_event_loop(|app| app.window().request_redraw());
            }
        };
        let stage = Rc::new(RefCell::new(Self {
            scene: Scene::Bare,
            album: Album::new(wake(app)),
            painter: None,
            waits: VecDeque::new(),
            frames: Frames::new(wake(app)),
            projector: None,
            held: None,
            shape: None,
            looks: true,
            drawn: 0,
            calls: false,
        }));
        let (mine, weak) = (stage.clone(), app.as_weak());
        app.window().set_rendering_notifier(move |state, api| {
            let Some(app) = weak.upgrade() else { return };
            let mut stage = mine.borrow_mut();
            match state {
                RenderingState::RenderingSetup => stage.begin(api),
                RenderingState::BeforeRendering => stage.paint(&app),
                RenderingState::RenderingTeardown => {
                    if let Some(painter) = stage.painter.take() {
                        painter.close();
                    }
                    if let Some(projector) = stage.projector.take() {
                        projector.close();
                    }
                }
                _ => {}
            }
        })?;
        Ok(stage)
    }

    fn begin(&mut self, api: &GraphicsAPI<'_>) {
        let GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
            tracing::error!("the window has no OpenGL, so there are no pictures");
            return;
        };
        match Painter::new(get_proc_address) {
            Ok(painter) => self.painter = Some(painter),
            // The words are all there, and everything can be pressed.
            Err(error) => tracing::error!(error, "there are no pictures"),
        }
        match trochlea_frame::Painter::new(get_proc_address) {
            Ok(projector) => self.projector = Some(projector),
            // The sound plays all the same.
            Err(error) => tracing::error!(%error, "videos have no picture"),
        }
    }

    pub fn show(&mut self, scene: Scene) {
        self.scene = scene;
        self.looks = true;
    }

    /// The next film is another one, whatever its number.
    pub fn forget(&mut self) {
        self.held = None;
        self.shape = None;
    }

    /// Whether the frame that is there belongs to this film.
    pub fn holds(&self, film: u32) -> bool {
        self.held == Some(film)
    }

    /// The place for the frames of a video.
    pub fn frames(&self) -> Frames {
        self.frames.clone()
    }

    /// Draws the frame of the video. True when there is one.
    fn project(&mut self, app: &ui::App, pixels: f64) -> bool {
        let (Scene::Film(film), Some(projector)) = (&self.scene, &mut self.projector) else {
            return false;
        };
        if self.held != Some(film.of) {
            projector.nothing();
            self.held = Some(film.of);
            self.shape = None;
        }
        if let Err(error) = projector.follow(&self.frames) {
            tracing::warn!(%error, "a frame was not drawn");
        }
        let shape = projector.size();
        if shape.is_some() && shape != self.shape {
            // The picture may have another form than the page thought. The page is laid out again after this drawing.
            self.shape = shape;
            let weak = app.as_weak();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(app) = weak.upgrade() {
                    app.invoke_resized();
                }
            });
        }
        if shape.is_none() || film.stuck {
            return false;
        }
        let size = app.window().size();
        let (area, turn) = film.area(pixels);
        projector.draw((size.width, size.height), area, turn);
        true
    }

    fn paint(&mut self, app: &ui::App) {
        self.drawn += 1;
        if std::mem::take(&mut self.calls) {
            let weak = app.as_weak();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(app) = weak.upgrade() {
                    app.invoke_seen();
                }
            });
        }
        let pixels = f64::from(app.window().scale_factor());
        let has_frame = self.project(app, pixels);
        let Some(painter) = &mut self.painter else {
            return;
        };
        self.waits.extend(self.album.take());
        for got in self.waits.drain(..self.waits.len().min(AT_ONCE)) {
            painter.keep(got);
        }
        if !self.waits.is_empty() {
            app.window().request_redraw();
        }
        let moment = Moment {
            past: app.global::<ui::Moving>().get_past() as f64,
            rolled: f64::from(app.get_rolled()),
            controls: f64::from(app.get_controls()),
        };
        let (wants, drawing): (Vec<Want>, Drawing) = match &self.scene {
            Scene::Bare => return,
            Scene::Shots(shots) => (shots.wants(pixels), shots.at(moment)),
            Scene::Page(page) => (page.wants(pixels), page.at(moment)),
            Scene::Film(film) => {
                // While a video plays, this runs for each of its frames, and nothing new is needed.
                let new = std::mem::take(&mut self.looks);
                let wants = if new { film.wants(pixels) } else { Vec::new() };
                (wants, film.at(moment, has_frame))
            }
        };
        if !wants.is_empty() {
            let on_its_way = |want: &Want| self.waits.iter().any(|got| got.want == *want);
            let missing = wants
                .into_iter()
                .filter(|want| painter.misses(want) && !on_its_way(want))
                .collect();
            self.album.ask(missing);
        }
        let size = app.window().size();
        painter.draw(&drawing, (size.width, size.height), pixels);
    }

    /// Waits until every picture is read. True when the next drawing has more to show than the last one. For tests: the
    /// window never waits.
    pub fn rest(&self) -> bool {
        self.album.rest() || !self.waits.is_empty()
    }
}
