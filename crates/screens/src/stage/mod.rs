//! What lies on the ground now, and how it gets there. Slint calls it before it draws its own items.
//!
//! Slint and the ground share one clock, `Moving` in `ui/tokens.slint`. So a picture and its title never part on their way.

mod page;
mod shot;

use std::{cell::RefCell, collections::VecDeque, fmt, rc::Rc};

use slint::{ComponentHandle, GraphicsAPI, RenderingState, SetRenderingNotifierError};

pub(crate) use page::{At, Ground, Look, Movement, Pane, Still};
pub(crate) use shot::{Files, Shot, Shots};

use crate::{
    ground::{Album, Drawing, Painter, Want},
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
}

/// How far the movement is, and how far the page is rolled.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    /// In ms from the start of the movement.
    pub past: f64,
    /// In px.
    pub rolled: f64,
}

pub(crate) struct Stage {
    pub scene: Scene,
    album: Album,
    painter: Option<Painter>,
    /// Read, and not yet with the graphics chip.
    waits: VecDeque<crate::ground::Got>,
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
        let weak = app.as_weak();
        let wake = move || {
            // An error means that the window is gone.
            let _ = weak.upgrade_in_event_loop(|app| app.window().request_redraw());
        };
        let stage = Rc::new(RefCell::new(Self {
            scene: Scene::Bare,
            album: Album::new(wake),
            painter: None,
            waits: VecDeque::new(),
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
    }

    fn paint(&mut self, app: &ui::App) {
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
        let pixels = f64::from(app.window().scale_factor());
        let moment = Moment {
            past: app.global::<ui::Moving>().get_past() as f64,
            rolled: f64::from(app.get_rolled()),
        };
        let (wants, drawing): (Vec<Want>, Drawing) = match &self.scene {
            Scene::Bare => return,
            Scene::Shots(shots) => (shots.wants(pixels), shots.at(moment)),
            Scene::Page(page) => (page.wants(pixels), page.at(moment)),
        };
        let on_its_way = |want: &Want| self.waits.iter().any(|got| got.want == *want);
        let missing = wants
            .into_iter()
            .filter(|want| painter.misses(want) && !on_its_way(want))
            .collect();
        self.album.ask(missing);
        let size = app.window().size();
        painter.draw(&drawing, (size.width, size.height), pixels);
    }

    /// Waits until every picture is read. True when the next drawing has more to show than the last one. For tests: the
    /// window never waits.
    pub fn rest(&self) -> bool {
        self.album.rest() || !self.waits.is_empty()
    }
}
