//! The light follows the mouse, but it knows where the mouse is going. While that travels towards the words in the light, the
//! pictures on its way do not take the light. Without this, half of the videos could not be played with a mouse.
//!
//! The way is a wedge: from where the mouse was a moment ago to the far corners of the words. A mouse inside of the wedge
//! that comes nearer to the words is on its way. When it rests, or turns away, the picture under it gets the light.

use std::time::Duration;

use crate::pieces::Rect;

/// A mouse that rests for so long means the picture under it.
pub(crate) const REST: Duration = Duration::from_millis(260);
/// So long ago he was there.
const TRAIL: Duration = Duration::from_millis(90);
/// How far beside the wedge still counts, in radians.
const BESIDE: f64 = 0.16;

type Point = (f64, f64);

#[derive(Clone, Debug, Default)]
pub(super) struct Intent {
    trail: Vec<(Point, Duration)>,
}

impl Intent {
    /// The mouse is here now. `words`: where the words in the light are. True when it is on its way to them.
    pub fn moved(&mut self, to: Point, now: Duration, words: Rect) -> bool {
        self.trail.retain(|(_, at)| now.saturating_sub(*at) < TRAIL);
        let from = self.trail.first().map(|(from, _)| *from);
        self.trail.push((to, now));
        from.is_some_and(|from| heads(from, to, words))
    }

    /// Whether it has moved at all. A row that slides under a resting mouse does not take the light.
    pub fn is_at(&self, place: Point) -> bool {
        self.trail.last().is_some_and(|(last, _)| *last == place)
    }
}

fn heads(from: Point, to: Point, words: Rect) -> bool {
    let (right, end) = (words.x + words.width, words.y + words.height);
    let far = |(x, y): Point| {
        let across = (words.x - x).max(x - right).max(0.0);
        let down = (words.y - y).max(y - end).max(0.0);
        across.hypot(down)
    };
    if far(to) == 0.0 {
        return true;
    }
    if far(to) >= far(from) - 0.5 {
        return false;
    }
    let way = (to.1 - from.1).atan2(to.0 - from.0);
    let corners = [
        (words.x, words.y),
        (right, words.y),
        (right, end),
        (words.x, end),
    ];
    let turns = corners.map(|(x, y)| {
        let turn = (y - from.1).atan2(x - from.0) - way;
        turn.sin().atan2(turn.cos())
    });
    let least = turns.iter().copied().fold(f64::INFINITY, f64::min);
    let most = turns.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    least <= BESIDE && most >= -BESIDE
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: Rect = Rect {
        x: 400.0,
        y: 400.0,
        width: 200.0,
        height: 100.0,
    };

    fn ms(time: u64) -> Duration {
        Duration::from_millis(time)
    }

    fn goes(way: &[Point]) -> bool {
        let mut intent = Intent::default();
        let mut on_its_way = false;
        for (step, place) in (0..).zip(way) {
            on_its_way = intent.moved(*place, ms(step * 16), WORDS);
        }
        on_its_way
    }

    #[test]
    fn a_mouse_that_travels_to_the_words_leaves_the_light_where_it_is() {
        assert!(goes(&[(100.0, 100.0), (130.0, 130.0), (160.0, 160.0)]));
        assert!(goes(&[(500.0, 100.0), (505.0, 140.0)]));
        assert!(goes(&[(300.0, 450.0), (450.0, 450.0)]), "it is there");
    }

    #[test]
    fn a_mouse_that_goes_anywhere_else_takes_the_light_along() {
        assert!(!goes(&[(100.0, 100.0)]), "it only came");
        assert!(!goes(&[(100.0, 100.0), (60.0, 60.0)]), "it goes away");
        // Nearer, but past the words.
        assert!(!goes(&[(100.0, 100.0), (100.0, 160.0), (100.0, 220.0)]));
    }

    #[test]
    fn only_the_last_moment_counts() {
        let mut intent = Intent::default();
        assert!(!intent.moved((100.0, 100.0), ms(0), WORDS));
        // It rested there, and then it moved a little.
        assert!(!intent.moved((110.0, 110.0), ms(500), WORDS));
        assert!(intent.is_at((110.0, 110.0)) && !intent.is_at((100.0, 100.0)));
    }
}
