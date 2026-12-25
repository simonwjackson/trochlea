//! The video that is open: its picture, the strip of moments, and the handle that stands where the time is.

use std::path::Path;

use trochlea_frame::{Area, Turn};

use super::{Files, Moment};
use crate::{
    ground::{Drawing, File, Lies, Paint, Piece, Shape, Want},
    layout::{CUT, SLOPE},
    pieces::Rect,
};

const NIGHT: [f32; 3] = [0.0; 3];
const BONE: [f32; 3] = [244.0 / 255.0, 240.0 / 255.0, 231.0 / 255.0];
const THIRD: [f32; 3] = [160.0 / 255.0, 154.0 / 255.0, 142.0 / 255.0];
/// The light runs a little ahead of the time, and falls off over so many px, in pieces of 3 px.
const AHEAD: f64 = 54.0;
const STEP: f64 = 3.0;
const FALLS: f64 = 0.55;
/// How much of a moment that waits is there.
const WAITS: f64 = 0.92;
/// The handle, and the mark where he was before he took it.
const HANDLE: f64 = 3.0;
const ORIGIN: f64 = 2.0;
/// The last frame of a video that is over.
const OVER: f64 = 0.3;
/// Moments are as wide as this at most. Their files are small.
const WIDE: u32 = 640;

/// One moment in the strip.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slice {
    /// In px, at half the height of the strip.
    pub left: f64,
    pub right: f64,
    /// In the light, and while it waits. Missing until the moments have come.
    pub files: Option<(File, File)>,
    /// The middle of its largest face, and the height of the eyes, as parts of the picture.
    pub look_at: (f64, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strip {
    pub rect: Rect,
    pub slices: Vec<Slice>,
    /// Where the time is.
    pub now: f64,
    /// Where it was before his hand took it.
    pub origin: Option<f64>,
    /// How far the handle reaches over the strip. `None`: the video is over, and there is nothing to hold.
    pub lift: Option<f64>,
    /// From here down to the foot of the window the picture is covered.
    pub band: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Film {
    /// Which film these frames are of.
    pub of: u32,
    /// The size of the window as it is held: across, when it is turned.
    pub window: (f64, f64),
    pub turned: bool,
    pub picture: Rect,
    /// What the page showed, and where all of it lies. It waits here until the first frame.
    pub poster: Option<(Files, Lies)>,
    pub ended: bool,
    /// It does not play, so not even its last frame is shown.
    pub stuck: bool,
    /// The moment under his hand. It covers the picture as long as he holds the strip.
    pub under_hand: Option<File>,
    pub strip: Option<Strip>,
    /// The dark behind words that stand on the picture.
    pub dark: Vec<Rect>,
    /// Every moment, so that each is there when his hand comes to it.
    pub moments: Vec<(File, File)>,
}

pub(crate) fn file(path: &Path) -> File {
    File::new(path.to_owned())
}

impl Film {
    /// Where the frame goes in the window, in its pixels.
    #[allow(clippy::cast_possible_truncation)] // The painter counts in single precision.
    pub fn area(&self, pixels: f64) -> (Area, Turn) {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.picture;
        let area = |x: f64, y: f64, width: f64, height: f64| Area {
            x: (x * pixels) as f32,
            y: (y * pixels) as f32,
            width: (width * pixels) as f32,
            height: (height * pixels) as f32,
        };
        if self.turned {
            let right = self.window.1 - y - height;
            (area(right, x, height, width), Turn::Right)
        } else {
            (area(x, y, width, height), Turn::Upright)
        }
    }

    pub fn wants(&self, pixels: f64) -> Vec<Want> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Pixels of a screen.
        let whole = |width: f64| (width * pixels).ceil() as u32;
        let poster = self.poster.iter().flat_map(|(files, lies)| {
            [
                (files.glow.clone(), 32),
                (files.night.clone(), whole(lies.width)),
            ]
        });
        let strip = self.strip.iter().flat_map(|strip| &strip.slices);
        let strip = strip.filter_map(|slice| slice.files.clone());
        let moments = strip.chain(self.moments.iter().cloned());
        let moments = moments.flat_map(|(lit, night)| [(lit, WIDE), (night, WIDE)]);
        let mut wants: Vec<Want> = Vec::new();
        for (file, width) in poster.chain(moments) {
            if !wants.iter().any(|want| want.file == file) {
                wants.push(Want { file, width });
            }
        }
        wants
    }

    /// Everything over the frame. `has_frame`: whether one was drawn.
    pub fn at(&self, moment: Moment, has_frame: bool) -> Drawing {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.picture;
        let whole = Shape::upright(x, y, width, height);
        let mut pieces = Vec::new();
        if let Some((files, lies)) = self.poster.as_ref().filter(|_| !has_frame || self.stuck) {
            pieces.push(Piece::new(whole, Paint::Plain(NIGHT)));
            pieces.push(Piece::new(
                whole,
                Paint::Picture {
                    file: files.night.clone(),
                    until: Some(files.glow.clone()),
                    lies: *lies,
                    bright: 1.0,
                },
            ));
        } else if self.stuck {
            pieces.push(Piece::new(whole, Paint::Plain(NIGHT)));
        }
        if self.ended {
            pieces.push(Piece::new(whole, Paint::Plain(NIGHT)).strength(1.0 - OVER));
        }
        if let Some(file) = &self.under_hand {
            // A moment is as wide as the picture, or a little wider when the picture is higher than it.
            let wide = width.max(height * 16.0 / 9.0);
            let lies = Lies {
                left: x + (width - wide) / 2.0,
                top: y + (height - wide * 9.0 / 16.0) / 2.0,
                width: wide,
            };
            pieces.push(Piece::new(
                whole,
                Paint::Picture {
                    file: file.clone(),
                    until: None,
                    lies,
                    bright: 1.0,
                },
            ));
        }
        for rect in &self.dark {
            let shape = Shape::upright(rect.x, rect.y, rect.width, rect.height);
            pieces.push(Piece::new(shape, Paint::Plain(NIGHT)));
        }
        if let Some(strip) = &self.strip {
            strip.draw(self.window, moment.controls, &mut pieces);
        }
        Drawing {
            pieces,
            from: 0.0,
            to: f64::INFINITY,
            turned: self.turned,
        }
    }
}

impl Strip {
    /// A piece of the strip between two places. Its sides lean, except at the edges of the window.
    fn sheet(&self, left: f64, right: f64) -> Shape {
        let Rect {
            y, width, height, ..
        } = self.rect;
        self.leaning(left.max(0.0), right.min(width), y, y + height)
    }

    fn leaning(&self, left: f64, right: f64, top: f64, end: f64) -> Shape {
        let Rect {
            y, width, height, ..
        } = self.rect;
        let middle = y + height / 2.0;
        let side = |x: f64| {
            let at = |y: f64| {
                if x <= 0.0 || x >= width {
                    x.clamp(0.0, width)
                } else {
                    CUT.mul_add(y - middle, x)
                }
            };
            (at(top), at(end))
        };
        Shape {
            top,
            end,
            left: side(left),
            right: side(right),
        }
    }

    /// Where all of a moment lies, so that its face is in sight.
    fn lies(&self, slice: &Slice) -> Lies {
        let Rect { y, height, .. } = self.rect;
        let Slice { left, right, .. } = *slice;
        let lean = SLOPE * height / 2.0;
        let full = 4.0f64.mul_add(lean, right - left);
        let wide = (height * 16.0 / 9.0).max(full);
        let high = wide * 9.0 / 16.0;
        let (across, down) = slice.look_at;
        let x = across.mul_add(-wide, f64::midpoint(left, right));
        let top = 0.45f64.mul_add(height, y) - down * high;
        Lies {
            left: x.max(right + lean - wide).min(left - lean),
            top: top.max(y + height - high).min(y),
            width: wide,
        }
    }

    fn draw(&self, (width, height): (f64, f64), strength: f64, pieces: &mut Vec<Piece>) {
        if strength < 0.002 {
            return;
        }
        let begins = pieces.len();
        if let Some(top) = self.band {
            let shape = Shape::upright(0.0, top, width, height - top);
            pieces.push(Piece::new(shape, Paint::Plain(NIGHT)));
        }
        for slice in &self.slices {
            let Some((lit, night)) = &slice.files else {
                continue;
            };
            let lies = self.lies(slice);
            let picture = |file: &File, shape: Shape| {
                let paint = Paint::Picture {
                    file: file.clone(),
                    until: None,
                    lies,
                    bright: 1.0,
                };
                Piece::new(shape, paint)
            };
            let (left, right) = (slice.left, slice.right);
            if right > self.now {
                let shape = self.sheet(left.max(self.now), right);
                pieces.push(picture(night, shape).strength(WAITS));
            }
            if left < self.now {
                pieces.push(picture(lit, self.sheet(left, right.min(self.now))));
            }
            if left < self.now && right > self.now {
                let mut ahead = 0.0;
                while ahead < AHEAD && self.now + ahead < right {
                    let from = self.now + ahead;
                    let shape = self.sheet(from, right.min(from + STEP));
                    let falls = (1.0 - ahead / AHEAD).powi(2);
                    pieces.push(picture(lit, shape).strength(FALLS * falls));
                    ahead += STEP;
                }
            }
        }
        let Rect {
            y, height: high, ..
        } = self.rect;
        let line = |x: f64, thick: f64, (top, end): (f64, f64), colour| {
            let shape = Shape {
                left: self.leaning(x, x, top, end).left,
                right: self.leaning(x, x, top, end).left,
                top,
                end,
            };
            let half = thick / 2.0;
            let shape = Shape {
                left: (shape.left.0 - half, shape.left.1 - half),
                right: (shape.right.0 + half, shape.right.1 + half),
                ..shape
            };
            Piece::new(shape, Paint::Plain(colour))
        };
        if let Some(lift) = self.lift {
            pieces.push(line(self.now, HANDLE, (y - lift - 1.0, y + high), BONE));
        }
        if let Some(origin) = self.origin {
            pieces.push(line(origin, ORIGIN, (y - 8.0, y + high + 8.0), THIRD));
        }
        for piece in &mut pieces[begins..] {
            piece.strength *= strength;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn strip() -> Strip {
        let name = |name: &str| File::new(name.into());
        Strip {
            rect: Rect {
                x: 0.0,
                y: 600.0,
                width: 1280.0,
                height: 100.0,
            },
            slices: vec![
                Slice {
                    left: 0.0,
                    right: 298.5,
                    files: Some((name("a"), name("a-night"))),
                    look_at: (0.5, 0.45),
                },
                Slice {
                    left: 301.5,
                    right: 600.0,
                    files: Some((name("b"), name("b-night"))),
                    look_at: (0.9, 0.2),
                },
            ],
            now: 400.0,
            origin: None,
            lift: Some(18.0),
            band: Some(590.0),
        }
    }

    fn film() -> Film {
        Film {
            of: 1,
            window: (1280.0, 720.0),
            turned: false,
            picture: Rect {
                x: 0.0,
                y: 0.0,
                width: 1280.0,
                height: 720.0,
            },
            poster: None,
            ended: false,
            stuck: false,
            under_hand: None,
            strip: Some(strip()),
            dark: Vec::new(),
            moments: Vec::new(),
        }
    }

    const THERE: Moment = Moment {
        past: 1000.0,
        rolled: 0.0,
        controls: 1.0,
    };

    #[test]
    fn what_he_saw_is_in_the_light_and_the_rest_waits() {
        let pieces = film().at(THERE, true).pieces;
        let named = |name: &str| -> Vec<&Piece> {
            let is = |piece: &&Piece| matches!(&piece.paint, Paint::Picture { file, .. } if file.ends_with(name));
            pieces.iter().filter(is).collect()
        };
        assert!(named("a-night").is_empty() && named("a").len() == 1);
        // The light ends where the time is, and runs a little ahead of it.
        let lit = named("b");
        assert!((lit[0].shape.right.0 + lit[0].shape.right.1 - 800.0).abs() < 1e-9);
        assert!(
            lit[1..]
                .windows(2)
                .all(|two| two[0].strength > two[1].strength)
        );
        assert!(named("b-night")[0].shape.holds(500.0, 650.0));
    }

    #[test]
    fn a_moment_covers_its_piece_and_keeps_its_face_in_sight() {
        let strip = strip();
        for slice in &strip.slices {
            let lies = strip.lies(slice);
            let shape = strip.sheet(slice.left, slice.right).bounds();
            let high = lies.width * 9.0 / 16.0;
            assert!(lies.left <= shape[0] + 1e-9 && lies.left + lies.width >= shape[2] - 1e-9);
            assert!(lies.top <= 600.0 && lies.top + high >= 700.0 - 1e-9);
        }
    }

    #[test]
    fn without_controls_nothing_lies_on_the_picture() {
        let hidden = Moment {
            controls: 0.0,
            ..THERE
        };
        assert!(film().at(hidden, true).pieces.is_empty());
    }

    #[test]
    fn a_picture_across_an_upright_window_fills_it() {
        let film = Film {
            window: (1075.0, 486.0),
            turned: true,
            picture: Rect {
                x: 105.5,
                y: 0.0,
                width: 864.0,
                height: 486.0,
            },
            ..film()
        };
        let (area, turn) = film.area(2.0);
        assert_eq!(turn, Turn::Right);
        // The window is 972 pixels wide and 2150 high.
        let Area {
            x,
            y,
            width,
            height,
        } = area;
        assert_eq!([x, y, width, height], [0.0, 211.0, 972.0, 1728.0]);
    }
}
