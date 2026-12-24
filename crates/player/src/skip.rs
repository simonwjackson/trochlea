//! Which parts of a video are skipped (D40), and what "Go back" does (R3). Pure.

use trochlea_youtube::Part;

/// A part with less than this left is not worth a jump.
const WORTH_MS: u32 = 300;

/// How he came to a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    /// He jumped there himself.
    ByHand(u32),
    /// The video goes on where he stopped, or begins.
    Resumed(u32),
}

/// The parts of one video.
#[derive(Clone, Debug, Default)]
pub(crate) struct Skipper {
    /// Missing until the server has answered. The picture does not wait for it.
    parts: Option<Vec<Part>>,
    /// He wanted to see these, now or some other day.
    kept: Vec<(u32, u32)>,
    came: Option<Came>,
    last: Option<Part>,
}

impl Skipper {
    pub fn new(kept: Vec<(u32, u32)>) -> Self {
        Self {
            kept,
            ..Self::default()
        }
    }

    pub fn know(&mut self, parts: Vec<Part>) {
        self.parts = Some(parts);
    }

    /// People change the edges of a part by a second or two, or two parts become one. So it is the same one when he kept
    /// at least half of it.
    fn is_kept(&self, part: &Part) -> bool {
        let common =
            |(from, to): &(u32, u32)| part.to_ms.min(*to).saturating_sub(part.from_ms.max(*from));
        let most = self.kept.iter().map(common).max().unwrap_or(0);
        most.saturating_mul(2) >= part.to_ms - part.from_ms
    }

    /// What is skipped when the video plays into it, for whoever draws the whole video.
    pub fn will_skip(&self) -> Vec<Part> {
        let parts = self.parts.iter().flatten();
        parts.filter(|part| !self.is_kept(part)).copied().collect()
    }

    fn at(&self, at_ms: u32) -> Option<&Part> {
        self.parts
            .iter()
            .flatten()
            .find(|part| (part.from_ms..part.to_ms).contains(&at_ms))
    }

    /// He jumped here himself. What he looks for himself is never hidden (R1).
    pub fn jumped(&mut self, to_ms: u32) {
        self.came = Some(Came::ByHand(to_ms));
    }

    /// The video goes on where he stopped. In the middle of a part he was watching it. At its beginning he was not.
    pub fn resumed(&mut self, at_ms: u32) {
        self.came = Some(Came::Resumed(at_ms));
    }

    /// Whether he went into this part himself. It plays to its end then, once.
    fn is_free(&self, part: &Part) -> bool {
        match self.came {
            Some(Came::ByHand(at)) => (part.from_ms..part.to_ms).contains(&at),
            Some(Came::Resumed(at)) => (part.from_ms + 1..part.to_ms).contains(&at),
            None => false,
        }
    }

    /// The part to skip now, if the video plays here.
    pub fn skip(&mut self, at_ms: u32) -> Option<Part> {
        self.parts.as_ref()?;
        let part = self.at(at_ms).copied();
        if !part.is_some_and(|part| self.is_free(&part)) {
            // He has left the part that he went into. When he plays into it again, it is a part like any other.
            self.came = None;
        }
        let part = part?;
        let worth = part.to_ms - at_ms >= WORTH_MS;
        if self.came.is_some() || !worth || self.is_kept(&part) {
            return None;
        }
        self.last = Some(part);
        Some(part)
    }

    /// Where the next part begins that may have to be skipped, so that nobody looks too late.
    pub fn next(&self, at_ms: u32) -> Option<u32> {
        self.parts
            .iter()
            .flatten()
            .map(|part| part.from_ms)
            .find(|from| *from > at_ms)
    }

    /// "Go back": the part that was skipped last. From now on it is kept.
    pub fn go_back(&mut self) -> Option<Part> {
        let part = self.last.take()?;
        self.kept.push((part.from_ms, part.to_ms));
        Some(part)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use trochlea_youtube::PartKind;

    fn part(from_ms: u32, to_ms: u32) -> Part {
        Part {
            from_ms,
            to_ms,
            kind: PartKind::Sponsor,
            length_ms: None,
        }
    }

    fn skipper(kept: Vec<(u32, u32)>) -> Skipper {
        let mut skipper = Skipper::new(kept);
        skipper.know(vec![part(0, 5000), part(60_000, 90_000)]);
        skipper
    }

    #[test]
    fn d40_a_part_is_skipped_when_the_video_plays_into_it() {
        let mut skipper = skipper(Vec::new());
        assert_eq!(
            skipper.skip(0).unwrap().to_ms,
            5000,
            "also at the very start"
        );
        assert_eq!(skipper.skip(5000), None, "its end is outside");
        assert_eq!(skipper.next(5000), Some(60_000));
        assert_eq!(skipper.skip(59_999), None);
        assert_eq!(skipper.skip(60_100).unwrap().to_ms, 90_000);
        assert_eq!(
            skipper.skip(89_900),
            None,
            "a tenth of a second is no jump worth"
        );
        assert_eq!(skipper.next(60_100), None);
    }

    #[test]
    fn r1_where_he_jumps_himself_nothing_is_skipped() {
        let mut skipper = skipper(Vec::new());
        skipper.jumped(60_000);
        assert_eq!(skipper.skip(60_000), None);
        assert_eq!(skipper.skip(80_000), None);
        // Once he has left it, it is a part like any other.
        assert_eq!(skipper.skip(95_000), None);
        skipper.jumped(50_000);
        assert!(skipper.skip(60_050).is_some());
    }

    #[test]
    fn d47_a_video_that_goes_on_inside_a_part_plays_it() {
        let mut skipper = skipper(Vec::new());
        skipper.resumed(70_000);
        assert_eq!(skipper.skip(70_000), None);
        skipper.resumed(0);
        assert!(
            skipper.skip(0).is_some(),
            "at its start he has seen nothing of it"
        );
    }

    #[test]
    fn parts_that_come_late_still_count() {
        // He sits in the sponsor since two seconds when the server answers.
        let mut late = Skipper::new(Vec::new());
        late.resumed(0);
        assert_eq!(late.skip(62_000), None);
        late.know(vec![part(60_000, 90_000)]);
        assert!(late.skip(62_100).is_some());
        // And here he went to it himself, before anybody knew.
        let mut late = Skipper::new(Vec::new());
        late.jumped(70_000);
        assert_eq!(late.skip(70_000), None);
        late.know(vec![part(60_000, 90_000)]);
        assert_eq!(late.skip(75_000), None);
    }

    #[test]
    fn r3_after_go_back_a_part_is_never_skipped_again() {
        let mut skipper = skipper(Vec::new());
        assert_eq!(skipper.go_back(), None, "nothing was skipped yet");
        skipper.skip(60_100).unwrap();
        assert_eq!(skipper.go_back(), Some(part(60_000, 90_000)));
        assert_eq!(skipper.skip(60_100), None);
        assert_eq!(skipper.go_back(), None, "once");
        skipper.jumped(10_000);
        assert_eq!(skipper.skip(60_100), None, "also after another jump");
    }

    #[test]
    fn r3_a_kept_part_stays_kept_when_its_edges_move() {
        assert_eq!(skipper(vec![(58_500, 91_000)]).skip(60_100), None);
        assert_eq!(skipper(vec![(75_000, 95_000)]).skip(60_100), None, "a half");
        assert!(
            skipper(vec![(80_000, 95_000)]).skip(60_100).is_some(),
            "another one"
        );
    }
}
