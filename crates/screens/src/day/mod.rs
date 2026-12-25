//! The first page: it is laid out, put on the ground, and moved from one light to the next.

mod draw;
mod intent;
mod sight;
mod work;

use std::{sync::Arc, time::Duration};

use slint::Global;

use crate::{
    layout::{Side, Window},
    pages::{Act, Choices, Place, TWELVE},
    pieces::Rect,
    show::{Acts, Slot, px},
    stage::{Files, Ground, Look, Movement, Pane, Scene, Stage},
    ui,
};
use intent::Intent;
pub(crate) use intent::REST;
use sight::{Rolled, Sight};
use work::{Care, Job, Laid, Shapes, Work, work};

/// What he sees now.
#[derive(Debug)]
struct Now {
    place: Place,
    choices: Arc<Choices>,
    laid: Laid,
    sight: Sight,
    panes: Vec<Pane>,
}

#[derive(Debug)]
pub(crate) struct FirstPage {
    work: Work,
    /// What the worker was asked for last.
    asked: Option<(Shapes, Window)>,
    laid: Option<Laid>,
    now: Option<Now>,
    slot: Slot,
    intent: Intent,
    /// How far he rolled the pages that he left.
    left: Vec<(Place, Window, f64)>,
    /// The last page that stood here, and in which window.
    stood: Option<(Place, Window)>,
}

/// What a drawing of the page needs from around it.
pub(crate) struct Room<'a> {
    pub app: &'a ui::App,
    pub stage: &'a mut Stage,
    pub acts: &'a mut Acts<Act>,
    pub place: &'a Place,
    pub window: Window,
    /// He wants less movement.
    pub still: bool,
}

/// How a mouse that moved changes the light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointed {
    /// It goes to this video at once.
    Light(usize),
    /// Only when the mouse stays there.
    Rests(usize),
    Nothing,
}

fn panes(choices: &Choices) -> Vec<Pane> {
    let pane = |choice: &crate::pages::Choice| Pane {
        files: (choice.picture.as_ref()).map(|picture| Files::of(&picture.folder)),
        look: if choice.shape.state == crate::layout::State::Refused {
            Look::Refused
        } else if choice.watched {
            Look::Watched
        } else {
            Look::Plain
        },
        high: {
            let (width, height) = choice.shape.picture.size;
            f64::from(height) / f64::from(width.max(1))
        },
    };
    choices.all().map(pane).collect()
}

/// The videos themselves, whatever happened to them.
fn same_videos(one: &Shapes, other: &Shapes) -> bool {
    let titles = |shapes: &Shapes| -> Vec<Vec<String>> {
        let page = |page: &Vec<crate::layout::Shape>| {
            page.iter().map(|shape| shape.title.clone()).collect()
        };
        shapes.iter().map(page).collect()
    };
    titles(one) == titles(other)
}

impl FirstPage {
    /// `wake` is called on another thread, when a page is laid out.
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        Self {
            work: work(wake),
            asked: None,
            laid: None,
            now: None,
            slot: Slot::default(),
            intent: Intent::default(),
            left: Vec::new(),
            stood: None,
        }
    }

    /// Takes what the worker has done. True when there is something new to draw.
    pub fn worked(&mut self) -> bool {
        let Some(laid) = self.work.take().pop() else {
            return false;
        };
        self.laid = Some(laid);
        true
    }

    /// Waits for the worker. For tests: the window never waits.
    pub fn rest(&self) {
        self.work.rest();
    }

    /// He left the page.
    pub fn leave(&mut self) {
        self.now = None;
    }

    /// As if the app was started just now.
    pub fn begin_again(&mut self) {
        self.now = None;
        self.stood = None;
        self.left.clear();
    }

    fn ask(&mut self, choices: &Choices, window: Window) {
        let shapes = || -> Vec<Vec<_>> {
            let page = |page: &Vec<crate::pages::Choice>| {
                page.iter().map(|choice| choice.shape.clone()).collect()
            };
            choices.pages.iter().map(page).collect()
        };
        let shapes = shapes();
        let before = self.asked.as_ref();
        if before.is_some_and(|(asked, wide)| **asked == shapes && *wide == window) {
            return;
        }
        let shapes = Arc::new(shapes);
        let known = before.is_some_and(|(asked, _)| same_videos(asked, &shapes));
        let same_window = before.is_some_and(|(_, wide)| *wide == window);
        let job = |care| Job {
            shapes: shapes.clone(),
            window,
            care,
        };
        match (known, same_window) {
            // Something happened to a video, or its picture came. The rows stay where they are.
            (true, true) => self.work.ask([job(Care::Same)]),
            // The window changes its size, maybe many times in a second.
            (true, false) => self.work.ask([job(Care::Same), job(Care::Best)]),
            // The first twelve are there before those that he does not see yet.
            (false, _) if shapes.len() > 1 => {
                let first = Job {
                    shapes: Arc::new(vec![shapes[0].clone()]),
                    window,
                    care: Care::Best,
                };
                self.work.ask([first, job(Care::Best)]);
            }
            (false, _) => self.work.ask([job(Care::Best)]),
        }
        self.asked = Some((shapes, window));
    }

    /// Draws the page as it is laid out now, and asks for a new one when it no longer fits. False when he still sees the page
    /// that he had.
    pub fn draw(&mut self, choices: Choices, room: Room<'_>) -> bool {
        self.ask(&choices, room.window);
        let choices = Arc::new(choices);
        let is_there = (self.now.as_ref()).is_some_and(|now| now.place == *room.place);
        let laid = self.laid.as_ref().filter(|laid| {
            // While he pulls at the window, he sees the page of a moment ago. One that he does not see yet waits until it
            // fits.
            is_there || laid.window == room.window
        });
        let laid = laid.filter(|laid| {
            let shapes = choices.pages.iter().zip(laid.shapes.iter());
            !laid.pages.is_empty()
                && shapes.clone().count() == laid.pages.len()
                && shapes.clone().all(|(page, shapes)| {
                    page.len() == shapes.len()
                        && page
                            .iter()
                            .zip(shapes)
                            .all(|(choice, shape)| choice.shape == *shape)
                })
        });
        let Some(laid) = laid.cloned() else {
            // Until the new page is there, he sees the one that he had: it is only a moment old. The light goes where he
            // sends it, and waits for its page.
            if !is_there {
                self.now = None;
                room.stage.show(Scene::Bare);
                room.app.set_showing(ui::Showing::Nothing);
                return true;
            }
            return false;
        };
        let choices = if choices.pages.len() > laid.pages.len() {
            // Those that he does not see yet are still being laid out.
            Arc::new(Choices {
                pages: choices.pages[..laid.pages.len()].to_vec(),
                lit: choices.lit.min(laid.pages.len() * TWELVE - 1),
                last: None,
                ..(*choices).clone()
            })
        } else {
            choices
        };
        self.go(choices, laid, room);
        true
    }

    fn go(&mut self, choices: Arc<Choices>, laid: Laid, room: Room<'_>) {
        let Room {
            app,
            stage,
            acts,
            place,
            still,
            ..
        } = room;
        let panes = panes(&choices);
        let all = panes.len();
        let lit = choices.lit.min(all.saturating_sub(1));
        let ends = choices.last.is_some();
        let scale = laid.pages[0].scale;
        let height = scale.height - scale.top - scale.bottom - scale.foot;
        let another_day = (self.now.as_ref()).is_some_and(|now| {
            now.place == *place && !same_videos(&first_of(&now.laid), &first_of(&laid))
        });
        let (by, seen) = self.rolled(app, place, laid.window, another_day);
        let rolled = Rolled { by, height };
        let before = self.now.take().filter(|now| {
            now.place == *place
                && !another_day
                && now.panes.len() <= all
                && now.laid.window == laid.window
        });
        let opened = before.as_ref().and_then(|now| {
            let same = now.sight.still.lit == lit;
            if same {
                let side = now.sight.side;
                let sight = Sight::of(&laid.pages, lit, side, ends)?;
                // The row in the light stays where it is.
                let by = rolled.by + sight.still.tops[lit] - now.sight.still.tops[lit];
                return Some((sight, by.max(0.0)));
            }
            let from = Sight::of(&laid.pages, now.sight.still.lit, now.sight.side, ends)?;
            sight::opens(&laid.pages, &from, lit, ends, rolled)
        });
        let Some((sight, to)) = opened.or_else(|| {
            let sight = Sight::of(&laid.pages, lit, Side::Below, ends)?;
            let to = if seen {
                rolled.by
            } else {
                sight::into_sight(&sight, &laid.pages, rolled.by, height)
            };
            Some((sight, to))
        }) else {
            return;
        };
        let past = ui::Moving::get(app).get_past() as f64;
        let was = match &stage.scene {
            Scene::Page(page) => Some(page.movement.clone()),
            _ => None,
        };
        let known = before
            .as_ref()
            .filter(|now| now.panes.len() == all && !still);
        let changed = known.is_some_and(|now| {
            now.sight.still != sight.still
                || now.panes.iter().zip(&panes).any(|(a, b)| a.look != b.look)
        });
        let movement = match (known, was) {
            (Some(_), Some(was)) if !changed => was,
            (Some(now), Some(was)) => {
                let slide = to - rolled.by;
                let from = (&now.sight.still, now.panes.as_slice());
                let way = Movement::new(was.pose(past), from, (&sight.still, &panes), slide);
                ui::Moving::get(app).invoke_go();
                way
            }
            _ => {
                ui::Moving::get(app).invoke_stop();
                Movement::none(&sight.still, &panes)
            }
        };
        let light = before.as_ref().map(|now| now.sight.still.lit);
        if light.is_some_and(|light| light != lit) {
            self.slot = self.slot.other();
        }
        app.set_day(draw::day(&sight, &choices, &movement, (height, &scale)));
        app.set_names(draw::names(&sight, &choices, &movement, &scale));
        app.set_eyes(draw::eyes(&sight, &panes, &movement));
        let opens_up = before.as_ref().is_some_and(|now| {
            let another_row =
                (now.sight.still.tops[lit] - now.sight.still.tops[now.sight.still.lit]).abs() > 0.5;
            !sight.still.tall && sight.side == Side::Above && another_row && changed
        });
        if let Some(stand) = sight.stand(&laid.pages) {
            let all = choices.all().nth(lit);
            if let Some(choice) = all {
                let rides = if opens_up {
                    (stand.zone.1 - stand.zone.0) * 0.5
                } else {
                    0.0
                };
                let words = draw::words(stand, choice, &sight, &scale, choices.offline, acts);
                // Told again while they are on their way, they go on.
                let on_their_way = match self.slot {
                    Slot::A => app.get_words_a(),
                    Slot::B => app.get_words_b(),
                };
                let (from, to) = if known.is_some() && !changed {
                    (on_their_way.from, on_their_way.to)
                } else {
                    (px(movement.from().away(lit, &sight.still) + rides), 0.0)
                };
                let words = ui::WordsView { from, to, ..words };
                match self.slot {
                    Slot::A => app.set_words_a(words),
                    Slot::B => app.set_words_b(words),
                }
                app.set_a_on(self.slot == Slot::A);
                self.leaves(
                    app,
                    light.filter(|light| *light != lit),
                    &movement,
                    &sight,
                    before.as_ref(),
                );
            }
        }
        stage.show(Scene::Page(Box::new(Ground {
            widths: widths(&laid),
            panes: panes.clone(),
            movement,
            from: scale.top,
            to: scale.top + height,
        })));
        app.set_showing(ui::Showing::Day);
        if (to - rolled.by).abs() > 0.01 {
            app.invoke_roll_day_to(px(to));
        }
        self.now = Some(Now {
            place: place.clone(),
            choices,
            laid,
            sight,
            panes,
        });
    }

    /// How far the page is rolled, and whether he has seen it like this. A new day begins at its top, and in another window
    /// he did not roll it himself.
    fn rolled(
        &mut self,
        app: &ui::App,
        place: &Place,
        window: Window,
        another_day: bool,
    ) -> (f64, bool) {
        let now = f64::from(app.get_day_rolled());
        let (rolled, seen) = match self.stood.replace((place.clone(), window)) {
            None => (now, false),
            Some((stood, _)) if stood == *place && another_day => (0.0, false),
            Some((stood, before)) if stood == *place => (now, before == window),
            Some((stood, before)) => {
                self.left.retain(|(left, ..)| *left != stood);
                self.left.push((stood, before, now));
                let left = self.left.iter().find(|(left, ..)| left == place);
                left.map_or((0.0, false), |(_, before, rolled)| {
                    (*rolled, *before == window)
                })
            }
        };
        if (rolled - now).abs() > 0.0 {
            app.invoke_roll_day_to(px(rolled));
        }
        (rolled, seen)
    }

    /// The words that were in the light go with their row, as long as he still sees them.
    fn leaves(
        &self,
        app: &ui::App,
        old: Option<usize>,
        movement: &Movement,
        sight: &Sight,
        before: Option<&Now>,
    ) {
        let Some((old, before)) = old.zip(before) else {
            return;
        };
        let still = &before.sight.still;
        let (from, to) = (
            movement.from().away(old, still),
            sight.still.tops[old] - still.tops[old],
        );
        let leave = |view: ui::WordsView| ui::WordsView {
            from: px(from),
            to: px(to),
            ..view
        };
        match self.slot {
            Slot::A => app.set_words_b(leave(app.get_words_b())),
            Slot::B => app.set_words_a(leave(app.get_words_a())),
        }
    }

    pub fn lit(&self) -> Option<usize> {
        Some(self.now.as_ref()?.sight.still.lit)
    }

    /// Where the picture of a video is in the window, on a page that is rolled so far.
    pub fn stands(&self, video: usize, rolled: f64) -> Option<[f64; 4]> {
        let now = self.now.as_ref()?;
        let rect = now.sight.still.panels.get(video)?.rect;
        let top = now.laid.pages[0].scale.top;
        Some([rect.x, rect.y + top - rolled, rect.width, rect.height])
    }

    /// Everything in the light that can be pressed, and where it is in the window. The plate comes first.
    pub fn pressed(&self, app: &ui::App) -> Vec<[f64; 4]> {
        let Some(now) = &self.now else {
            return Vec::new();
        };
        let words = match self.slot {
            Slot::A => app.get_words_a(),
            Slot::B => app.get_words_b(),
        };
        let down = now.laid.pages[0].scale.top - f64::from(app.get_day_rolled());
        let plate = &words.plate;
        let plate = [plate.x, plate.y, plate.width, plate.height].map(f64::from);
        let press =
            |press: ui::PressView| [press.x, press.middle - 8.0, press.width, 16.0].map(f64::from);
        let all = std::iter::once(plate).chain(slint::Model::iter(&words.presses).map(press));
        all.map(|[x, y, width, height]| [x, y + down, width, height])
            .collect()
    }

    /// The video at a place of the page.
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> {
        let now = self.now.as_ref()?;
        now.sight.hit(&now.laid.pages[0].scale, x, y)
    }

    /// The arrow keys: one video on or back, or the nearest one of another row.
    pub fn step(&self, across: i32, down: i32) -> Option<usize> {
        let now = self.now.as_ref()?;
        let lit = now.sight.still.lit;
        if down != 0 {
            return now.sight.next_row(down > 0);
        }
        let next = lit.checked_add_signed(across as isize)?;
        (next < now.panes.len()).then_some(next)
    }

    /// What Enter does: it plays the video in the light, or what else stands on its plate.
    pub fn plays(&self) -> Option<Act> {
        let now = self.now.as_ref()?;
        Some(now.choices.all().nth(now.sight.still.lit)?.act.clone())
    }

    /// The mouse moved. `on_page` is its place there, and `place` the one in the window.
    pub fn pointed(&mut self, on_page: (f64, f64), place: (f64, f64), at: Duration) -> Pointed {
        let hit = self.hit(on_page.0, on_page.1);
        let Some(now) = &self.now else {
            return Pointed::Nothing;
        };
        // In the tall form the page would jump under every mouse that passes, so only a click moves the light there. A row
        // that slides under a resting mouse does not take it either.
        if now.sight.still.tall || self.intent.is_at(place) {
            return Pointed::Nothing;
        }
        let Some(stand) = now.sight.stand(&now.laid.pages) else {
            return Pointed::Nothing;
        };
        let up = place.1 - on_page.1 + now.sight.by;
        let plate = &stand.words.plate;
        let quiet = stand.words.refuse.as_ref();
        let left = quiet.map_or(plate.x, |quiet| quiet.x.min(plate.x));
        let right = quiet.map_or(0.0, |quiet| quiet.x + quiet.width);
        let right = right.max(plate.x + plate.width);
        let top = plate.y.min(stand.zone.0);
        let end = (plate.y + plate.height).max(stand.zone.1);
        let words = Rect {
            x: left,
            y: top + up,
            width: right - left,
            height: end - top,
        };
        let on_its_way = self.intent.moved(place, at, words);
        match hit.filter(|hit| *hit != now.sight.still.lit) {
            None => Pointed::Nothing,
            Some(hit) if on_its_way => Pointed::Rests(hit),
            Some(hit) => Pointed::Light(hit),
        }
    }
}

fn first_of(laid: &Laid) -> Shapes {
    Arc::new(laid.shapes.iter().take(1).cloned().collect())
}

/// How wide each picture gets, while it waits and in the light.
fn widths(laid: &Laid) -> Vec<(f64, f64)> {
    let page = |page: &Arc<crate::layout::Page>| -> Vec<(f64, f64)> {
        let video = |(i, shown): (usize, &crate::layout::Shown)| {
            let waits = shown.picture.width;
            let lit = [Side::Below, Side::Above]
                .into_iter()
                .filter_map(|side| Some(page.lit(i, side)?.panels[i].picture.width));
            (waits, lit.fold(waits, f64::max))
        };
        page.asleep().panels.iter().enumerate().map(video).collect()
    };
    laid.pages.iter().flat_map(page).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::{
        ground::{LONGEST, Paint},
        layout::{Area, Day, Picture, Shape, State},
        stage::Moment,
    };

    fn video(number: usize) -> Shape {
        Shape {
            title: format!("Video number {number} of this day"),
            who: "Ask the Signpost".to_owned(),
            why: "Because you follow it".to_owned(),
            act: "8:33".to_owned(),
            refuse: Some("Not for me".to_owned()),
            state: State::Plain,
            picture: Picture {
                size: (1280, 720),
                faces: Vec::new(),
                words: Vec::new(),
                middle: (0.5, 0.5),
                own: Area {
                    left: 0.0,
                    top: 0.0,
                    right: 1.0,
                    bottom: 1.0,
                },
                matters: Vec::new(),
            },
        }
    }

    /// Where a waiting picture is seen at each moment of a movement: its top, in the window.
    fn seen(ground: &Ground, file: &str, past: f64, rolled: f64) -> Option<f64> {
        let drawing = ground.at(Moment {
            past,
            rolled,
            controls: 0.0,
        });
        let named = |paint: &Paint| match paint {
            Paint::Picture { file: of, .. } => of.ends_with(file),
            _ => false,
        };
        let piece = drawing.pieces.iter().find(|piece| named(&piece.paint))?;
        Some(piece.shape.top)
    }

    #[test]
    fn the_row_that_he_taps_stays_under_his_finger_all_the_way() {
        for (window, tall) in [
            (Window::new(486.0, 1075.0), true),
            (Window::new(1280.0, 800.0), false),
        ] {
            let day = Day::new((0..12).map(video).collect());
            let pages = vec![Arc::new(day.page(&window).unwrap())];
            let height = window.height - 48.0;
            let panes: Vec<Pane> = (0..12)
                .map(|i| Pane {
                    files: Some(Files::of(std::path::Path::new(&format!("/pictures/{i}")))),
                    look: Look::Plain,
                    high: 9.0 / 16.0,
                })
                .collect();
            let mut looked = 0;
            for lit in 1..12 {
                let before = Sight::of(&pages, 0, Side::Below, false).unwrap();
                let rect = before.still.panels[lit].rect;
                let by = (rect.y + rect.height + 60.0 - height).max(0.0);
                let rolled = Rolled { by, height };
                let (sight, to) = sight::opens(&pages, &before, lit, false, rolled).unwrap();
                // When the picture or its words would not be in sight, the page rolls farther. Then the row moves too.
                let stays = by + sight.still.tops[lit] - before.still.tops[lit];
                if (to - stays).abs() > 0.5 {
                    continue;
                }
                let now = Movement::none(&before.still, &panes).pose(LONGEST);
                let movement = Movement::new(
                    now,
                    (&before.still, &panes),
                    (&sight.still, &panes),
                    to - by,
                );
                let ground = Ground {
                    panes: panes.clone(),
                    movement,
                    widths: vec![(100.0, 100.0); 12],
                    from: 0.0,
                    to: height,
                };
                // Another picture of the same row, that waits before and after.
                let same = |i: &usize| (before.still.tops[*i] - before.still.tops[lit]).abs() < 0.5;
                let Some(mate) = (0..12).filter(same).find(|i| *i != lit && *i != 0) else {
                    continue;
                };
                let file = format!("{mate}/night.jpg");
                let first = before.still.tops[mate] - by;
                for step in 0..=42 {
                    let past = f64::from(step) * 10.0;
                    let top = seen(&ground, &file, past, to).unwrap();
                    assert!(
                        (top - first).abs() < 0.6,
                        "{window:?}, light {lit}: after {past} ms video {mate} is at {top}, and was at {first}"
                    );
                }
                looked += 1;
            }
            assert!(
                looked > 3,
                "{window:?}: only {looked} lights left their row alone"
            );
            assert_eq!(pages[0].is_tall(), tall);
        }
    }

    #[test]
    fn a_movement_that_he_interrupts_goes_on_from_where_it_is() {
        let window = Window::new(486.0, 1075.0);
        let day = Day::new((0..12).map(video).collect());
        let pages = vec![Arc::new(day.page(&window).unwrap())];
        let pane = Pane {
            files: Some(Files::of(std::path::Path::new("/pictures/x"))),
            look: Look::Plain,
            high: 9.0 / 16.0,
        };
        let panes = vec![pane; 12];
        let still = |lit| Sight::of(&pages, lit, Side::Below, false).unwrap().still;
        let (first, second, third) = (still(0), still(3), still(6));
        let way = Movement::none(&first, &panes);
        let way = Movement::new(way.pose(1000.0), (&first, &panes), (&second, &panes), 80.0);
        let half = way.pose(150.0);
        let next = Movement::new(half.clone(), (&second, &panes), (&third, &panes), 40.0);
        let begins = next.pose(0.0);
        assert!((begins.slide - half.slide - 40.0).abs() < 1e-9);
        for (i, (now, then)) in half.names.iter().zip(&begins.names).enumerate() {
            assert_eq!((now.x, now.y), (then.x, then.y), "title {i} jumps");
        }
        // And it ends where the page is, with nothing left over.
        assert_eq!(
            next.pose(LONGEST),
            Movement::none(&third, &panes).pose(LONGEST)
        );
    }
}
