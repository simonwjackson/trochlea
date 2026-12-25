//! The page of the video that is open: it puts the controls into Slint and the pictures on the ground, and it hears a hand
//! on the strip.

mod draw;
mod eyes;

use std::path::Path;

use slint::{ComponentHandle, Model};

pub(crate) use eyes::Eyes;

use crate::{
    layout::{Leans, Window, crop},
    messages,
    pages::{Act, Phase, Watched},
    pieces::Rect,
    show::Acts,
    stage::{Files, Film, Scene, Slice, Stage, Strip, file},
    ui,
    watch::{self, Watch},
};

/// What a drawing of the page needs from around it.
pub(crate) struct Room<'a> {
    pub app: &'a ui::App,
    pub stage: &'a mut Stage,
    pub acts: &'a mut Acts<Act>,
    pub window: Window,
}

/// The strip as he sees it now, to know what his hand is on.
#[derive(Clone, Copy, Debug)]
struct Hand {
    /// How many ms one px of the strip has.
    px: f64,
    /// How far the strip reaches.
    width: f64,
}

#[derive(Debug, Default)]
pub(crate) struct FilmPage {
    hand: Option<Hand>,
    /// The window has the whole screen, because he asked for it here.
    full: bool,
}

const fn seconds(ms: u32) -> f64 {
    ms as f64 / 1000.0
}

/// A moment as the strip knows it.
fn known(moment: &messages::Moment) -> watch::Known<'_> {
    watch::Known {
        at: seconds(moment.at_ms),
        face: moment.face.map(|face| {
            [
                face.left,
                face.top,
                face.right - face.left,
                face.bottom - face.top,
            ]
        }),
        contrast: f64::from(moment.contrast),
        look: &moment.look,
    }
}

/// The whole picture that the page showed, as large as the video.
fn poster(watched: &Watched, rect: Rect) -> Option<(Files, crate::ground::Lies)> {
    let picture = watched.picture.as_ref()?;
    let size = (rect.width, rect.height);
    let placed = crop(&picture.known, size, Leans::default(), true);
    Some((
        Files::of(&picture.folder),
        crate::ground::Lies {
            left: rect.x + placed.left,
            top: rect.y + placed.top,
            width: placed.width,
        },
    ))
}

impl FilmPage {
    /// He left the video.
    pub fn leave(&mut self, app: &ui::App) {
        self.hand = None;
        self.screen(app, false);
    }

    /// Only when it changes: a window that he made large himself stays as it is.
    fn screen(&mut self, app: &ui::App, full: bool) {
        if self.full != full {
            self.full = full;
            app.window().set_fullscreen(full);
        }
    }

    pub fn draw(&mut self, watched: &Watched, room: Room<'_>) {
        let Room {
            app,
            stage,
            acts,
            window,
        } = room;
        self.screen(app, watched.full);
        let shape = stage
            .shape
            .filter(|_| stage.holds(watched.number))
            .map_or(16.0 / 9.0, |(width, height)| {
                f64::from(width) / f64::from(height.max(1))
            });
        // The window stays upright, and a wide picture lies across it.
        let turned = watched.full && window.height > window.width && shape > 1.0;
        let window = if turned {
            Window {
                width: window.height,
                height: window.width,
                top: 0.0,
                bottom: 0.0,
                ..window
            }
        } else {
            window
        };
        let (clock, now) = (watched.length_text(), watched.now_text());
        let cuts: Vec<(f64, f64)> = watched
            .cuts
            .iter()
            .map(|cut| (seconds(cut.from_ms), seconds(cut.to_ms)))
            .collect();
        let film = watch::Film {
            shape,
            title: &watched.video.title,
            channel: &watched.video.channel.name,
            follows: watched.follows,
            length: seconds(watched.length_ms),
            now: seconds(watched.at_ms),
            cuts: &cuts,
            clock: &clock,
            now_text: &now,
            note: watched.note.as_ref().map(|note| note.text.as_str()),
            back: watched.note.as_ref().is_some_and(|note| note.back),
        };
        let place = watch::watch(&window, &film);
        self.hand = Some(Hand {
            px: f64::from(watched.length_ms) / window.width,
            width: window.width,
        });
        app.set_film(draw::view(watched, &place, turned, acts));
        stage.show(Scene::Film(Box::new(ground(
            watched,
            &place,
            (&window, turned),
        ))));
        app.set_showing(ui::Showing::Film);
    }

    /// Everything over the video that can be pressed: what it says, and its middle in the window.
    pub fn hits(app: &ui::App) -> Vec<(String, (f64, f64))> {
        let film = app.get_film();
        let middle = |x: f32, y: f32| {
            let (x, y) = (f64::from(x), f64::from(y));
            // Turned a quarter clockwise, the top lies along the right side of the window.
            if film.turned {
                (f64::from(film.height) - y, x)
            } else {
                (x, y)
            }
        };
        let press = |press: ui::PressView| {
            let at = middle(press.x + press.width / 2.0, press.middle);
            (press.text.to_string(), at)
        };
        let plate = |plate: ui::PlateView| {
            let at = middle(plate.x + plate.width / 2.0, plate.y + plate.height / 2.0);
            (plate.text.to_string(), at)
        };
        let mut all = Vec::new();
        if film.controls {
            all.extend(
                film.keys
                    .iter()
                    .map(|key| (key.label.to_string(), middle(key.x, key.y))),
            );
            all.extend(film.presses.iter().map(press));
        }
        if film.menu.there {
            let choices = film.menu.choices.iter();
            all.extend(choices.map(|choice| {
                let x = choice.x + choice.width / 2.0;
                (choice.text.to_string(), middle(x, choice.middle))
            }));
        }
        if film.note.back.there {
            all.push(plate(film.note.back.clone()));
        }
        all.extend(film.stuck.plates.iter().map(plate));
        all.extend(film.stuck.presses.iter().map(press));
        if film.controls && film.tab.there {
            let y = film.strip_y + film.strip_height / 2.0;
            all.push(("strip".to_owned(), middle(film.tab.now, y)));
            all.push((
                "time".to_owned(),
                middle(
                    film.tab.x + film.tab.width / 2.0,
                    film.tab.y + film.tab.height / 2.0,
                ),
            ));
        }
        all
    }

    /// The moment of the video under a place of the strip.
    pub fn at(&self, x: f64) -> Option<u32> {
        let hand = self.hand?;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Inside of the video.
        let ms = (x.clamp(0.0, hand.width) * hand.px).round() as u32;
        Some(ms)
    }

    /// How many ms of the video one px of the strip has.
    pub fn px(&self) -> f64 {
        self.hand.map_or(1.0, |hand| hand.px)
    }
}

fn ground(watched: &Watched, place: &Watch, (window, turned): (&Window, bool)) -> Film {
    let known: Vec<_> = watched.moments.iter().map(known).collect();
    let now = seconds(watched.at_ms);
    let chosen = watch::moments(&place.strip, &known, now);
    let files = |i: usize| {
        let moment = &watched.moments[i];
        (file(&moment.picture), file(&moment.night))
    };
    let slice = |(cell, shown): (&watch::Cell, &Option<watch::Shown>)| Slice {
        left: cell.left,
        right: cell.right,
        files: shown.map(|shown| files(shown.moment)),
        look_at: shown
            .and_then(|shown| shown.face)
            .map_or((0.5, 0.45), |[left, top, width, height]| {
                (left + width / 2.0, 0.45f64.mul_add(height, top))
            }),
    };
    let strip = watched.stuck.is_none().then(|| Strip {
        rect: place.strip.rect,
        slices: place.strip.cells.iter().zip(&chosen).map(slice).collect(),
        now: place.strip.now,
        origin: watched.held_from.map(|from| place.strip.x(seconds(from))),
        lift: (watched.phase != Phase::Ended).then_some(place.tab.lift),
        // Where the strip stands on the picture, everything below it is dark.
        band: (place.strip.rect.y < place.picture.y + place.picture.height)
            .then_some(place.strip.rect.y - place.scale.gut),
    });
    // The moment that is nearest to his hand.
    let under_hand = watched.held_from.and_then(|_| {
        let far = |moment: &&messages::Moment| moment.at_ms.abs_diff(watched.at_ms);
        watched.moments.iter().min_by_key(far)
    });
    Film {
        of: watched.number,
        window: (window.width, window.height),
        turned,
        picture: place.picture,
        poster: poster(watched, place.picture),
        ended: watched.phase == Phase::Ended,
        stuck: watched.stuck.is_some(),
        under_hand: under_hand.map(|moment| file(Path::new(&moment.picture))),
        strip,
        dark: draw::dark(watched, place),
        moments: (0..watched.moments.len()).map(files).collect(),
    }
}
