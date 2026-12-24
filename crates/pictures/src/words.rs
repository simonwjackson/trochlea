//! Words, with `PP-OCRv3`. The model says for each pixel how likely it lies on a word. Everything after that is counting.

use trochlea_core::Trouble;

use crate::{
    area::Area,
    filter::{percentile, photo_between, slopes},
    finder::Finder,
    photo::Photo,
};

/// What the model was trained with, for blue, green and red.
const LESS: [f32; 3] = [122.678_914_34, 116.668_767_62, 104.006_987_93];
const SCALE: f32 = 1.0 / 255.0;
/// A pixel belongs to a word when the model is this sure ...
const PIXEL: f32 = 0.3;
/// ... and a group of them is a word when it is this sure on average.
const WORD: f32 = 0.5;
/// The model draws words too small. Their box grows by this much of its area for each part of its edge.
const GROWS: f64 = 2.0;
/// Narrower groups are noise.
const NARROWEST: f64 = 3.0;
const AT_MOST: usize = 200;
/// The output of the model has a number for a name.
const OUTPUT: &str = "4";

/// Letters under this part of the height are texture, not words.
const SMALL: f64 = 0.025;
/// The same for what is only found in a small picture.
const LARGE: f64 = 0.03;

impl Finder {
    /// Boxes around words, tightened to the letters, from top to bottom.
    pub(crate) fn words(&self, photo: &Photo) -> Result<Vec<Area>, Trouble> {
        let mut boxes = self.words_at(photo, 1280, 736)?;
        // Large letters are found in a small picture.
        for word in self.words_at(photo, 640, 384)? {
            let known = boxes
                .iter()
                .map(|other| word.covered_by(other))
                .fold(0.0, f64::max);
            if word.height() >= LARGE && known < 0.6 {
                boxes.push(word);
            }
        }
        // A very small one shows a line as one piece, and says how far it goes.
        for wide in self.words_at(photo, 320, 192)? {
            for word in &mut boxes {
                if word.covered_by(&wide) > 0.7
                    && wide.height() < 1.9 * word.height()
                    && word.height() >= LARGE
                {
                    word.left = word.left.min(wide.left);
                    word.right = word.right.max(wide.right);
                }
            }
        }
        boxes.sort_by(|a, b| a.top.total_cmp(&b.top));
        Ok(tightened(photo, &boxes))
    }

    fn words_at(&self, photo: &Photo, width: usize, height: usize) -> Result<Vec<Area>, Trouble> {
        let [likely] =
            self.words
                .run(&photo_between(photo, width, height), LESS, SCALE, [OUTPUT])?;
        Ok(groups(&likely, width)
            .into_iter()
            .take(AT_MOST)
            .filter_map(|group| group.word(&likely, width, height))
            .collect())
    }
}

/// Pixels of one word that touch each other, also at a corner.
#[derive(Debug)]
struct Group {
    /// The first and last one of each line that has any: enough for its outline.
    edge: Vec<(usize, usize)>,
    pixels: Vec<usize>,
}

fn groups(likely: &[f32], width: usize) -> Vec<Group> {
    let height = likely.len() / width;
    let mut free: Vec<bool> = likely.iter().map(|value| *value > PIXEL).collect();
    let mut groups = Vec::new();
    for start in 0..free.len() {
        if !free[start] {
            continue;
        }
        free[start] = false;
        let (mut pixels, mut open) = (Vec::new(), vec![start]);
        while let Some(at) = open.pop() {
            pixels.push(at);
            let (x, y) = (at % width, at / width);
            for y in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for x in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    if std::mem::take(&mut free[y * width + x]) {
                        open.push(y * width + x);
                    }
                }
            }
        }
        pixels.sort_unstable();
        let edge = pixels
            .chunk_by(|a, b| a / width == b / width)
            .flat_map(|line| [line[0], line[line.len() - 1]])
            .map(|at| (at % width, at / width))
            .collect();
        groups.push(Group { edge, pixels });
    }
    groups
}

impl Group {
    /// The box of a word, as a part of the picture. Nothing when it is noise.
    fn word(&self, likely: &[f32], width: usize, height: usize) -> Option<Area> {
        if self.sure(likely, width) < WORD {
            return None;
        }
        let points: Vec<_> = self
            .edge
            .iter()
            .map(|(x, y)| (*x as f64, *y as f64))
            .collect();
        let around = Tilted::around(&points)?;
        if around.wide.min(around.high) < NARROWEST {
            return None;
        }
        let corners = around
            .grown(around.wide * around.high * GROWS / (2.0 * (around.wide + around.high)))
            .corners();
        let least = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::MAX, f64::min);
        let most = |of: fn(&(f64, f64)) -> f64| corners.iter().map(of).fold(f64::MIN, f64::max);
        let (width, height) = (width as f64, height as f64);
        Some(Area {
            left: (least(|at| at.0) / width).max(0.0),
            top: (least(|at| at.1) / height).max(0.0),
            right: (most(|at| at.0) / width).min(1.0),
            bottom: (most(|at| at.1) / height).min(1.0),
        })
    }

    /// The mean over the group and the holes in it.
    fn sure(&self, likely: &[f32], width: usize) -> f32 {
        let least = |values: &mut dyn Iterator<Item = usize>| values.min().unwrap_or_default();
        let (left, top) = (
            least(&mut self.edge.iter().map(|at| at.0)),
            least(&mut self.edge.iter().map(|at| at.1)),
        );
        let right = self.edge.iter().map(|at| at.0).max().unwrap_or_default();
        let bottom = self.edge.iter().map(|at| at.1).max().unwrap_or_default();
        // One more on each side, so that everything outside is connected.
        let (wide, high) = (right - left + 3, bottom - top + 3);
        let mut inside = vec![true; wide * high];
        let mut wall = vec![false; wide * high];
        for at in &self.pixels {
            wall[(at / width - top + 1) * wide + at % width - left + 1] = true;
        }
        let mut open = vec![0];
        inside[0] = false;
        while let Some(at) = open.pop() {
            let (x, y) = (at % wide, at / wide);
            let next = [
                (x > 0).then(|| at - 1),
                (x + 1 < wide).then(|| at + 1),
                (y > 0).then(|| at - wide),
                (y + 1 < high).then(|| at + wide),
            ];
            for at in next.into_iter().flatten() {
                if inside[at] && !wall[at] {
                    inside[at] = false;
                    open.push(at);
                }
            }
        }
        let (mut sum, mut count) = (0.0, 0.0);
        for (at, _) in inside.iter().enumerate().filter(|(_, inside)| **inside) {
            sum += likely[(at / wide + top - 1) * width + at % wide + left - 1];
            count += 1.0;
        }
        sum / count
    }
}

/// A box that may be tilted: its middle, the direction of its first side, and the lengths of both.
#[derive(Clone, Copy, Debug)]
struct Tilted {
    middle: (f64, f64),
    along: (f64, f64),
    wide: f64,
    high: f64,
}

impl Tilted {
    /// The smallest box around these points. One of its sides always lies on a side of their outline.
    fn around(points: &[(f64, f64)]) -> Option<Self> {
        let outline = outline(points);
        let sides = outline.iter().zip(outline.iter().cycle().skip(1));
        let boxes = sides.filter_map(|(a, b)| {
            let length = (b.0 - a.0).hypot(b.1 - a.1);
            (length > 0.0)
                .then(|| Self::along(&outline, ((b.0 - a.0) / length, (b.1 - a.1) / length)))
        });
        boxes.min_by(|a, b| (a.wide * a.high).total_cmp(&(b.wide * b.high)))
    }

    fn along(points: &[(f64, f64)], along: (f64, f64)) -> Self {
        let (mut from, mut to) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for (x, y) in points {
            let (u, v) = (x * along.0 + y * along.1, y * along.0 - x * along.1);
            (from, to) = ((from.0.min(u), from.1.min(v)), (to.0.max(u), to.1.max(v)));
        }
        let (u, v) = (f64::midpoint(from.0, to.0), f64::midpoint(from.1, to.1));
        Self {
            middle: (u * along.0 - v * along.1, u * along.1 + v * along.0),
            along,
            wide: to.0 - from.0,
            high: to.1 - from.1,
        }
    }

    fn grown(self, by: f64) -> Self {
        Self {
            wide: self.wide + 2.0 * by,
            high: self.high + 2.0 * by,
            ..self
        }
    }

    fn corners(self) -> [(f64, f64); 4] {
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(u, v)| {
            let (u, v) = (u * self.wide, v * self.high);
            (
                self.middle.0 + u * self.along.0 - v * self.along.1,
                self.middle.1 + u * self.along.1 + v * self.along.0,
            )
        })
    }
}

/// The points that a rubber band around all of them would touch.
fn outline(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut points = points.to_vec();
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup();
    let half = |points: &mut dyn Iterator<Item = (f64, f64)>| {
        let mut half: Vec<(f64, f64)> = Vec::new();
        for c in points {
            while let [.., a, b] = half.as_slice()
                && (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) <= 0.0
            {
                half.pop();
            }
            half.push(c);
        }
        half.pop();
        half
    };
    let mut outline = half(&mut points.iter().copied());
    outline.extend(half(&mut points.iter().rev().copied()));
    outline
}

/// The finder draws loosely. Letters have hard edges, and the ground behind them mostly has not.
fn tightened(photo: &Photo, boxes: &[Area]) -> Vec<Area> {
    let mut edges = vec![0.0f32; photo.pixels.len()];
    for channel in 0..3 {
        let (right, down) = slopes(&photo.channel(channel));
        for (edge, (right, down)) in edges.iter_mut().zip(right.values.iter().zip(&down.values)) {
            *edge = edge.max(right.abs() + down.abs());
        }
    }
    let (width, height) = (photo.width as f64, photo.height as f64);
    let mut words = Vec::new();
    for area in boxes {
        let (left, top) = ((area.left * width) as usize, (area.top * height) as usize);
        let right = ((area.right * width).ceil() as usize).min(photo.width);
        let bottom = ((area.bottom * height).ceil() as usize).min(photo.height);
        if left >= right || top >= bottom {
            continue;
        }
        let part: Vec<&[f32]> = (top..bottom)
            .map(|y| &edges[y * photo.width + left..y * photo.width + right])
            .collect();
        let hard = percentile(&part.concat(), 97.0) * 0.45;
        let is_hard = |edge: &f32| *edge > hard.max(90.0);
        let share = |count: usize, of: usize| count as f32 / of as f32;
        let lines: Vec<f32> = part
            .iter()
            .map(|line| share(line.iter().filter(|edge| is_hard(edge)).count(), line.len()))
            .collect();
        let columns: Vec<f32> = (0..right - left)
            .map(|x| {
                share(
                    part.iter().filter(|line| is_hard(&line[x])).count(),
                    part.len(),
                )
            })
            .collect();
        let (mut from, mut to) = ((left, top), (right, bottom));
        if let (Some(y), Some(x)) = (ends(&lines, 0.18), ends(&columns, 0.10))
            && (y.1 - y.0) as f64 > 0.4 * lines.len() as f64
        {
            (from, to) = ((left + x.0, top + y.0), (left + x.1 + 1, top + y.1 + 1));
        }
        let word = Area {
            left: from.0 as f64 / width,
            top: from.1 as f64 / height,
            right: to.0 as f64 / width,
            bottom: to.1 as f64 / height,
        };
        if word.height() >= SMALL {
            words.push(word);
        }
    }
    words
}

/// The first and the last line with enough hard edges, compared with its busiest ones.
fn ends(shares: &[f32], part: f32) -> Option<(usize, usize)> {
    let enough = part * percentile(shares, 90.0);
    Some((
        shares.iter().position(|share| *share > enough)?,
        shares.iter().rposition(|share| *share > enough)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilted_word_has_a_tilted_box() {
        // A line of 40 x 10, turned by 30 degrees.
        let (sin, cos) = 30f64.to_radians().sin_cos();
        let turn = |(x, y): (f64, f64)| (x * cos - y * sin + 50.0, x * sin + y * cos + 50.0);
        let points: Vec<_> = (0..=40)
            .flat_map(|x| (0..=10).map(move |y| (f64::from(x), f64::from(y))))
            .map(turn)
            .collect();
        let around = Tilted::around(&points).unwrap_or(Tilted {
            middle: (0.0, 0.0),
            along: (0.0, 0.0),
            wide: 0.0,
            high: 0.0,
        });
        let (long, short) = (around.wide.max(around.high), around.wide.min(around.high));
        assert!(
            (long - 40.0).abs() < 1e-6 && (short - 10.0).abs() < 1e-6,
            "{around:?}"
        );
        assert!(Tilted::around(&[(1.0, 1.0)]).is_none());
    }

    #[test]
    fn groups_touch_at_corners_and_count_their_holes() {
        // A ring of 5 x 5 and one pixel far away.
        let width = 12;
        let mut likely = vec![0.1; width * 8];
        for y in 1..6 {
            for x in 1..6 {
                if x == 1 || x == 5 || y == 1 || y == 5 {
                    likely[y * width + x] = 0.9;
                }
            }
        }
        likely[7 * width + 11] = 0.9;
        let groups = groups(&likely, width);
        assert_eq!(
            groups
                .iter()
                .map(|group| group.pixels.len())
                .collect::<Vec<_>>(),
            [16, 1]
        );
        let expected = (16.0 * 0.9 + 9.0 * 0.1) / 25.0;
        assert!((groups[0].sure(&likely, width) - expected).abs() < 1e-5);
        assert!(groups[1].word(&likely, width, 8).is_none(), "noise");
    }
}
