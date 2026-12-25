//! The first page on its way from one light to the next.
//!
//! A [`Still`] is the page when nothing moves, as the layout made it. A [`Pose`] is what he sees at one moment, and a
//! [`Movement`] leads from the pose that he sees now to the next still, wherever he is at that time. Slint takes the
//! places of the titles from the same two poses.

use super::{Files, Moment, seen_of};
use crate::{
    ground::{
        Drawing, FADE, File, GLOW_GOES_TALL, GLOW_TALL, LIGHT, LONGEST, Lies, Paint, Piece, ROW,
        ROW_TALL, SWEEP, Shape, Want, mix,
    },
    pieces::Rect,
};

/// The light that lies on the neighbours of the lit picture.
const FILM: f64 = 0.30;
/// How far the pictures sink that it does not reach.
const SINK: f64 = 0.10;
/// The light on bare ground, and what is left of it around a picture that he watched.
const GLOW: f64 = 0.46;
const GLOW_GONE: f64 = 0.12;
/// The cut, where no light falls on it, and in the light.
const CUT_COLOUR: [f32; 3] = [107.0 / 255.0, 101.0 / 255.0, 90.0 / 255.0];
const BONE: [f32; 3] = [244.0 / 255.0, 240.0 / 255.0, 231.0 / 255.0];
const THICK: f64 = 1.5;

/// What happened to a video since the night.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Look {
    #[default]
    Plain,
    Watched,
    Refused,
}

/// A video on the page. Without files its place stays dark.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pane {
    pub files: Option<Files>,
    pub look: Look,
    /// The height of the whole picture, as a part of its width.
    pub high: f64,
}

/// Where a picture is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct At {
    /// `x` and `width` at half its height.
    pub rect: Rect,
    pub leans: (bool, bool),
    pub lies: Lies,
}

impl At {
    fn shape(&self) -> Shape {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.rect;
        Shape::panel(x, y, width, height, self.leans)
    }

    fn middle(&self) -> (f64, f64) {
        (
            self.rect.x + self.rect.width / 2.0,
            self.rect.y + self.rect.height / 2.0,
        )
    }

    /// What is seen of the picture. Its light starts there.
    fn shines(&self, high: f64) -> Rect {
        seen_of(self.rect, self.lies, high)
    }

    /// How far a light is from this picture.
    fn far(&self, light: Rect) -> f64 {
        let (a, b) = (self.rect, light);
        let across = (a.x - b.x - b.width).max(b.x - a.x - a.width).max(0.0);
        let down = (a.y - b.y - b.height).max(b.y - a.y - a.height).max(0.0);
        across.hypot(down)
    }
}

/// The page when nothing moves. In endless mode all pages together, and every place is one from the top of the first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Still {
    pub lit: usize,
    /// The lit picture opens above its row.
    pub tall: bool,
    pub panels: Vec<At>,
    /// For each picture, where the waiting pictures of its row begin.
    pub tops: Vec<f64>,
    /// Where the lit picture waited, when its words stand there now.
    pub place: Option<At>,
    /// The title of each video.
    pub names: Vec<(f64, f64)>,
    /// The pieces of the cut, page by page.
    pub cuts: Vec<Vec<Shape>>,
    /// Where the lit picture touches the cut: from where to where.
    pub bead: Option<(f64, f64)>,
    pub reach: f64,
    /// How bright a waiting picture is that the light reaches.
    pub shade: f64,
}

/// How much of a picture is in the light.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Light {
    None,
    All,
    /// What lies in here. The light goes over it.
    In(Shape),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Panel {
    shape: Shape,
    lies: Lies,
    light: Light,
    bright: f64,
    film: f64,
    /// It appears in its place, or is not there.
    there: f64,
    /// A watched picture gets its colours back in the light.
    spent: f64,
}

impl Panel {
    fn lower(&self, by: f64) -> Self {
        Self {
            shape: self.shape.lower(by),
            lies: self.lies.lower(by),
            ..*self
        }
    }
}

/// What was there before, and leaves by itself.
#[derive(Clone, Debug, PartialEq)]
struct Ghost {
    /// Its picture, and the colours of that until it is there.
    files: Option<(File, File)>,
    shape: Shape,
    lies: Lies,
    /// It lies over the pictures that wait.
    lit: bool,
    there: f64,
}

impl Ghost {
    fn piece(&self, by: f64) -> Option<Piece> {
        let (file, colours) = self.files.clone()?;
        let paint = Paint::Picture {
            file,
            until: Some(colours),
            lies: self.lies.lower(by),
            bright: 1.0,
        };
        Some(Piece::new(self.shape.lower(by), paint).strength(self.there))
    }
}

/// The light on bare ground.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glow {
    video: usize,
    rect: Rect,
    strength: f64,
}

/// A title.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Name {
    pub x: f64,
    pub y: f64,
    pub there: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pose {
    lit: usize,
    lit_rect: Rect,
    reach: f64,
    panels: Vec<Panel>,
    ghosts: Vec<Ghost>,
    glow: Glow,
    /// The light that was there before.
    last: Option<Glow>,
    tops: Vec<f64>,
    cuts: Vec<Vec<Shape>>,
    bead: (f64, f64, f64),
    pub names: Vec<Name>,
    /// How far the whole page still has to slide.
    pub slide: f64,
}

impl Pane {
    /// The copy that he sees in the light, or while it waits. A watched one waits without colour, and gets those of the
    /// night in the light.
    fn file(&self, lit: bool) -> Option<(File, File)> {
        let files = self.files.as_ref()?;
        let file = match (self.look, lit) {
            (Look::Refused, _) => return None,
            (Look::Watched, false) => &files.gone,
            (Look::Watched, true) | (Look::Plain, false) => &files.night,
            (Look::Plain, true) => &files.lit,
        };
        Some((file.clone(), files.glow.clone()))
    }
}

/// The side of a picture that faces a place, as a piece without any width. The light enters and leaves there.
fn wipe(at: &At, place: (f64, f64)) -> Shape {
    let shape = at.shape();
    let middle = at.middle();
    let (across, down) = (place.0 - middle.0, place.1 - middle.1);
    if across.abs() * 1.2 > down.abs() {
        if across > 0.0 {
            Shape {
                left: shape.right,
                ..shape
            }
        } else {
            Shape {
                right: shape.left,
                ..shape
            }
        }
    } else if down > 0.0 {
        Shape {
            top: shape.end,
            left: (shape.left.1, shape.left.1),
            right: (shape.right.1, shape.right.1),
            ..shape
        }
    } else {
        Shape {
            end: shape.top,
            left: (shape.left.0, shape.left.0),
            right: (shape.right.0, shape.right.0),
            ..shape
        }
    }
}

impl Pose {
    pub fn of(still: &Still, panes: &[Pane]) -> Self {
        let lit = &still.panels[still.lit];
        let look = panes[still.lit].look;
        let light = lit.shines(panes[still.lit].high);
        let panel = |(i, (at, pane)): (usize, (&At, &Pane))| {
            let on = i == still.lit;
            let near = at.far(light) < 0.5 * still.reach;
            let watched = pane.look == Look::Watched;
            let sink = if near { 1.0 } else { 1.0 - SINK };
            Panel {
                shape: at.shape(),
                lies: at.lies,
                light: if on && pane.look == Look::Plain {
                    Light::All
                } else {
                    Light::None
                },
                bright: if on || watched {
                    1.0
                } else {
                    still.shade * sink
                },
                film: if near && !on && look == Look::Plain {
                    FILM
                } else {
                    0.0
                },
                there: if on && pane.look == Look::Refused {
                    0.0
                } else {
                    1.0
                },
                spent: if on && watched { 1.0 } else { 0.0 },
            }
        };
        let (from, to) = still
            .bead
            .unwrap_or((lit.rect.y, lit.rect.y + lit.rect.height));
        Self {
            lit: still.lit,
            lit_rect: light,
            reach: still.reach,
            panels: still
                .panels
                .iter()
                .zip(panes)
                .enumerate()
                .map(panel)
                .collect(),
            ghosts: Vec::new(),
            glow: Glow {
                video: still.lit,
                rect: light,
                strength: match look {
                    Look::Plain => GLOW,
                    Look::Watched => GLOW_GONE,
                    Look::Refused => 0.0,
                },
            },
            last: None,
            tops: still.tops.clone(),
            cuts: still.cuts.clone(),
            bead: (from, to, if still.bead.is_some() { 1.0 } else { 0.0 }),
            names: (still.names.iter().zip(panes).enumerate())
                .map(|(i, ((x, y), pane))| Name {
                    x: *x,
                    y: *y,
                    there: if i == still.lit || pane.look == Look::Refused {
                        0.0
                    } else {
                        1.0
                    },
                })
                .collect(),
            slide: 0.0,
        }
    }

    /// How far the row of a video is from where it goes.
    pub fn away(&self, video: usize, to: &Still) -> f64 {
        self.tops[video] - to.tops[video]
    }
}

/// From what he sees now to where everything goes.
#[derive(Clone, Debug)]
pub(crate) struct Movement {
    from: Pose,
    to: Pose,
    tall: bool,
}

impl Movement {
    /// Everything is in its place.
    pub fn none(still: &Still, panes: &[Pane]) -> Self {
        let pose = Pose::of(still, panes);
        Self {
            from: pose.clone(),
            to: pose,
            tall: still.tall,
        }
    }

    /// `now` is what he sees, `before` where that was going, and `slide` how far the page was rolled at once. `was` are the
    /// videos as they were until now.
    pub fn new(
        now: Pose,
        (before, was): (&Still, &[Pane]),
        (still, panes): (&Still, &[Pane]),
        slide: f64,
    ) -> Self {
        let mut way = Self {
            to: Pose::of(still, panes),
            from: now,
            tall: still.tall,
        };
        way.from.slide += slide;
        // What was leaving already goes on doing so.
        way.to.ghosts = (way.from.ghosts.iter())
            .map(|ghost| Ghost {
                there: 0.0,
                ..ghost.clone()
            })
            .collect();
        let lit = still.lit;
        if before.lit != lit {
            way.light((before, was), (still, panes));
        } else if was[lit].look != Look::Refused && panes[lit].look == Look::Refused {
            way.refuse(&was[lit], still);
        }
        way
    }

    fn light(&mut self, (before, was): (&Still, &[Pane]), (still, panes): (&Still, &[Pane])) {
        let (old, new) = (before.lit, still.lit);
        let plain = |video: usize| panes[video].look == Look::Plain;
        // In the tall form a picture is uncovered in full light, so no light travels over it. Only the first one, which
        // stands alone, never opens.
        let opens = |still: &Still, panes: &[Pane], video: usize| {
            still.tall && still.place.is_some() && panes[video].look != Look::Refused
        };
        if opens(before, was, old) {
            self.shut(old, &panes[old], still);
        } else if plain(old) {
            let now = self.from.panels[old];
            self.from.panels[old].light = match now.light {
                Light::All => Light::In(now.shape),
                other => other,
            };
            let light = self.to.glow.rect;
            let to = (light.x + light.width / 2.0, light.y + light.height / 2.0);
            self.to.panels[old].light = Light::In(wipe(&still.panels[old], to));
        }
        if opens(still, panes, new) {
            self.open(new, &panes[new], (before, still));
        } else if plain(new) {
            let from = still.panels[old].middle();
            self.from.panels[new].light = Light::In(wipe(&still.panels[new], from));
            self.to.panels[new].light = Light::In(still.panels[new].shape());
        }
        // The light on the ground starts where it was, and moves to where it is. In the tall form it comes where the
        // picture opens.
        let last = self.from.glow;
        let away = self.from.away(new, still);
        let to = self.to.glow.rect;
        let centred = |rect: Rect, on: Rect| Rect {
            x: on.x + (on.width - rect.width) / 2.0,
            y: on.y + (on.height - rect.height) / 2.0,
            ..rect
        };
        self.from.last = Some(last);
        self.to.last = Some(Glow {
            strength: 0.0,
            rect: if still.tall {
                last.rect
            } else {
                centred(last.rect, to)
            },
            ..last
        });
        self.from.glow = Glow {
            video: new,
            strength: 0.0,
            rect: if still.tall {
                Rect {
                    y: to.y + away,
                    ..to
                }
            } else {
                centred(to, last.rect)
            },
        };
    }

    /// The picture that opens: it begins as a line on top of its row, where the row is now. The waiting one goes out in
    /// its place, where the words come.
    fn open(&mut self, video: usize, pane: &Pane, (before, still): (&Still, &Still)) {
        let Some(place) = &still.place else { return };
        let away = self.from.away(video, still);
        let waited = before.panels[video];
        let ghost = Ghost {
            files: pane.file(false),
            shape: place.shape(),
            lies: Lies {
                top: place.rect.y + waited.lies.top - waited.rect.y,
                ..waited.lies
            },
            lit: false,
            there: 0.0,
        };
        self.from.ghosts.push(Ghost {
            shape: ghost.shape.lower(away),
            lies: ghost.lies.lower(away),
            there: self.from.panels[video].there,
            ..ghost.clone()
        });
        self.to.ghosts.push(ghost);
        let to = self.to.panels[video];
        let line = self.from.tops[video];
        self.from.panels[video] = Panel {
            shape: Shape {
                top: line,
                end: line,
                ..to.shape
            },
            lies: to.lies.lower(line - to.shape.end),
            ..to
        };
    }

    /// The picture that shuts: the rows above it cover it again, and the waiting one comes back in its row.
    fn shut(&mut self, video: usize, pane: &Pane, still: &Still) {
        let now = self.from.panels[video];
        let line = still.tops[video];
        let ghost = Ghost {
            files: pane.file(true),
            shape: now.shape,
            lies: now.lies,
            lit: true,
            there: 1.0,
        };
        self.to.ghosts.push(Ghost {
            shape: Shape {
                top: line,
                end: line,
                ..now.shape
            },
            lies: now.lies.lower(line - now.shape.end),
            ..ghost.clone()
        });
        self.from.ghosts.push(ghost);
        let away = self.from.away(video, still);
        let to = self.to.panels[video];
        self.from.panels[video] = Panel {
            there: 0.0,
            ..to.lower(away)
        };
    }

    /// "Not for me": the picture goes out where it is, and its row closes over it.
    fn refuse(&mut self, was: &Pane, still: &Still) {
        let now = self.from.panels[still.lit];
        let ghost = Ghost {
            files: was.file(true),
            shape: now.shape,
            lies: now.lies,
            lit: true,
            there: now.there,
        };
        let to = self.to.panels[still.lit].shape;
        self.to.ghosts.push(Ghost {
            shape: Shape {
                top: to.top,
                end: to
                    .top
                    .max(to.end.min(to.top + now.shape.end - now.shape.top)),
                ..now.shape
            },
            lies: now.lies.lower(to.top - now.shape.top),
            there: 0.0,
            ..ghost.clone()
        });
        self.from.ghosts.push(ghost);
    }

    pub const fn from(&self) -> &Pose {
        &self.from
    }

    pub const fn to(&self) -> &Pose {
        &self.to
    }

    /// What he sees after so many ms.
    pub fn pose(&self, past: f64) -> Pose {
        if past >= LONGEST {
            let mut end = self.to.clone();
            end.ghosts.clear();
            end.last = None;
            for (i, panel) in end.panels.iter_mut().enumerate() {
                if matches!(panel.light, Light::In(_)) {
                    panel.light = if i == end.lit {
                        Light::All
                    } else {
                        Light::None
                    };
                }
            }
            return end;
        }
        let (from, to) = (&self.from, &self.to);
        let row = if self.tall { ROW_TALL } else { ROW }.at(past);
        let light = LIGHT.at(past);
        let fade = FADE.at(past);
        let film = if self.tall { GLOW_TALL } else { LIGHT }.at(past);
        let goes = if self.tall { GLOW_GOES_TALL } else { LIGHT }.at(past);
        let panel = |(from, to): (&Panel, &Panel)| Panel {
            shape: from.shape.between(&to.shape, row),
            lies: from.lies.between(&to.lies, row),
            light: match (from.light, to.light) {
                (Light::In(from), Light::In(to)) => Light::In(from.between(&to, SWEEP.at(past))),
                (_, to) => to,
            },
            bright: mix(from.bright, to.bright, light),
            film: mix(from.film, to.film, film),
            there: mix(from.there, to.there, fade),
            spent: mix(from.spent, to.spent, light),
        };
        let ghost = |(from, to): (&Ghost, &Ghost)| Ghost {
            shape: from.shape.between(&to.shape, row),
            lies: from.lies.between(&to.lies, row),
            there: mix(from.there, to.there, fade),
            ..to.clone()
        };
        let glow = |from: &Glow, to: &Glow, part: f64| Glow {
            video: to.video,
            rect: between(from.rect, to.rect, row),
            strength: mix(from.strength, to.strength, part),
        };
        let name = |(from, to): (&Name, &Name)| Name {
            x: mix(from.x, to.x, row),
            y: mix(from.y, to.y, row),
            there: mix(from.there, to.there, (past / 120.0).clamp(0.0, 1.0)),
        };
        let cuts = |(from, to): (&Vec<Shape>, &Vec<Shape>)| -> Vec<Shape> {
            if from.len() != to.len() {
                return to.clone();
            }
            let pieces = from.iter().zip(to);
            pieces.map(|(from, to)| from.between(to, row)).collect()
        };
        Pose {
            panels: from.panels.iter().zip(&to.panels).map(panel).collect(),
            ghosts: from.ghosts.iter().zip(&to.ghosts).map(ghost).collect(),
            glow: glow(&from.glow, &to.glow, film),
            last: (from.last.as_ref().zip(to.last.as_ref())).map(|(from, to)| glow(from, to, goes)),
            tops: (from.tops.iter().zip(&to.tops))
                .map(|(from, to)| mix(*from, *to, row))
                .collect(),
            cuts: from.cuts.iter().zip(&to.cuts).map(cuts).collect(),
            bead: (
                mix(from.bead.0, to.bead.0, row),
                mix(from.bead.1, to.bead.1, row),
                mix(from.bead.2, to.bead.2, light),
            ),
            names: from.names.iter().zip(&to.names).map(name).collect(),
            slide: mix(from.slide, to.slide, row),
            lit: to.lit,
            lit_rect: to.lit_rect,
            reach: to.reach,
        }
    }
}

fn between(from: Rect, to: Rect, part: f64) -> Rect {
    Rect {
        x: mix(from.x, to.x, part),
        y: mix(from.y, to.y, part),
        width: mix(from.width, to.width, part),
        height: mix(from.height, to.height, part),
    }
}

/// The first page on the ground.
#[derive(Clone, Debug)]
pub(crate) struct Ground {
    pub panes: Vec<Pane>,
    pub movement: Movement,
    /// The widest that each picture gets while it waits, and in the light, in px.
    pub widths: Vec<(f64, f64)>,
    /// He sees the page between these two heights of the window.
    pub from: f64,
    pub to: f64,
}

impl Ground {
    /// What he sees first comes first: the colours of all, what waits, the one in the light, and then the light of others.
    pub fn wants(&self, pixels: f64) -> Vec<Want> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Pixels of a screen.
        let whole = |width: f64| (width * pixels).ceil() as u32;
        let lit = self.movement.to.lit;
        let all = || {
            let panes = self.panes.iter().zip(&self.widths).enumerate();
            panes.filter_map(|(i, (pane, widths))| Some((i, pane, pane.files.as_ref()?, widths)))
        };
        let want = |file: &File, width: f64| Want {
            file: file.clone(),
            width: whole(width),
        };
        // One that he refused has none now, and gets one again with "Undo".
        let light = |pane: &Pane, files: &Files| {
            pane.file(true)
                .map_or_else(|| files.lit.clone(), |(file, _)| file)
        };
        let colours = all().map(|(.., files, _)| want(&files.glow, 32.0));
        let on = all().filter(|(i, ..)| *i == lit);
        let on = on.map(|(_, pane, files, widths)| want(&light(pane, files), widths.1));
        let waits = all().map(|(_, pane, files, widths)| {
            let file = if pane.look == Look::Watched {
                &files.gone
            } else {
                &files.night
            };
            want(file, widths.0)
        });
        // Only the light of the page that he sees: in endless mode there may be hundreds.
        let near = all().filter(|(i, ..)| i.abs_diff(lit) <= 12 && *i != lit);
        let others = near.map(|(_, pane, files, widths)| want(&light(pane, files), widths.1));
        colours.chain(on).chain(waits).chain(others).collect()
    }

    pub fn at(&self, moment: Moment) -> Drawing {
        let pose = self.movement.pose(moment.past);
        let by = self.from - moment.rolled + pose.slide;
        let mut pieces = Vec::new();
        for glow in pose.last.iter().chain([&pose.glow]) {
            if let Some(files) = &self.panes[glow.video].files {
                let rect = Rect {
                    y: glow.rect.y + by,
                    ..glow.rect
                };
                pieces.push(
                    Piece::glow(files.glow.clone(), rect, 0.8 * pose.reach).strength(glow.strength),
                );
            }
        }
        let seen = |shape: &Shape| shape.end > self.from && shape.top < self.to;
        // The lit picture and the one that shuts lie over the others.
        let (over, under): (Vec<usize>, Vec<usize>) =
            (0..pose.panels.len()).partition(|i| *i == pose.lit);
        for video in under {
            self.panel(video, &pose, by, &seen, &mut pieces);
        }
        for ghost in pose.ghosts.iter().filter(|ghost| !ghost.lit) {
            pieces.extend(ghost.piece(by));
        }
        for ghost in pose.ghosts.iter().filter(|ghost| ghost.lit) {
            pieces.extend(ghost.piece(by));
        }
        for video in over {
            self.panel(video, &pose, by, &seen, &mut pieces);
        }
        let half = THICK / 2.0;
        let thin = |cut: &Shape| Shape {
            top: cut.top + by,
            end: cut.end + by,
            left: (cut.left.0 - half, cut.left.1 - half),
            right: (cut.right.0 + half, cut.right.1 + half),
        };
        let cuts: Vec<Shape> = pose.cuts.iter().flatten().map(thin).collect();
        for cut in cuts.iter().filter(|cut| seen(cut)) {
            pieces.push(Piece::new(*cut, Paint::Plain(CUT_COLOUR)));
        }
        let (from, to, strength) = pose.bead;
        for cut in cuts.iter().filter(|_| strength > 0.0) {
            // The light ends where the picture ends, so the bead is as high as that and as thin as the cut.
            let [left, _, right, _] = cut.bounds();
            let bead = Shape::upright(left - 1.0, from + by, right - left + 2.0, to - from);
            pieces.push(
                Piece::new(bead, Paint::Bead(BONE))
                    .within(*cut)
                    .strength(strength),
            );
        }
        Drawing {
            pieces,
            from: self.from,
            to: self.to,
            turned: false,
        }
    }

    fn panel(
        &self,
        video: usize,
        pose: &Pose,
        by: f64,
        seen: &impl Fn(&Shape) -> bool,
        pieces: &mut Vec<Piece>,
    ) {
        let (pane, panel) = (&self.panes[video], pose.panels[video].lower(by));
        let Some(files) = pane.files.as_ref().filter(|_| seen(&panel.shape)) else {
            return;
        };
        let picture = |file: &File, bright: f64| {
            let paint = Paint::Picture {
                file: file.clone(),
                until: Some(files.glow.clone()),
                lies: panel.lies,
                bright,
            };
            Piece::new(panel.shape, paint).strength(panel.there)
        };
        match pane.look {
            Look::Watched => pieces.push(picture(&files.gone, panel.bright)),
            Look::Plain if panel.light != Light::All => {
                pieces.push(picture(&files.night, panel.bright));
            }
            Look::Plain | Look::Refused => {}
        }
        if panel.film > 0.0
            && let Some(lit) = &self.panes[pose.lit].files
        {
            let around = Rect {
                y: pose.lit_rect.y + by,
                ..pose.lit_rect
            };
            let film = Piece::glow(lit.glow.clone(), around, 0.6 * pose.reach);
            pieces.push(film.within(panel.shape).strength(panel.film * panel.there));
        }
        match panel.light {
            Light::All => pieces.push(picture(&files.lit, 1.0)),
            Light::In(shape) => {
                pieces.push(picture(&files.lit, 1.0).within(shape.lower(by)));
            }
            Light::None if panel.spent > 0.0 => {
                pieces.push(picture(&files.night, 1.0).strength(panel.spent * panel.there));
            }
            Light::None => {}
        }
    }
}
