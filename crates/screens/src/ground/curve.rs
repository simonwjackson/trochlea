//! How fast something moves on its way.

/// A curve through two points, as in `cubic-bezier` of the design guide.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Curve(pub f64, pub f64, pub f64, pub f64);

/// Something that takes `time` ms, and begins after `wait` ms.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way {
    pub wait: f64,
    pub time: f64,
    /// Without one it goes at the same pace all the way.
    pub curve: Option<Curve>,
}

const fn way(time: f64, curve: Curve) -> Way {
    Way {
        wait: 0.0,
        time,
        curve: Some(curve),
    }
}

const fn even(wait: f64, time: f64) -> Way {
    Way {
        wait,
        time,
        curve: None,
    }
}

/// Rows, and everything that belongs to them.
pub(crate) const ROW: Way = way(320.0, Curve(0.3, 0.0, 0.1, 1.0));
/// The same where the lit picture opens above its row.
pub(crate) const ROW_TALL: Way = way(360.0, Curve(0.32, 0.0, 0.16, 1.0));
/// The light goes over a picture.
pub(crate) const SWEEP: Way = way(260.0, Curve(0.3, 0.0, 0.2, 1.0));
/// The light on the ground, and what stands in the shade.
pub(crate) const LIGHT: Way = way(240.0, Curve(0.3, 0.0, 0.3, 1.0));
pub(crate) const GLOW_TALL: Way = even(160.0, 200.0);
pub(crate) const GLOW_GOES_TALL: Way = even(0.0, 110.0);
/// A picture that comes or goes out in its place.
pub(crate) const FADE: Way = even(0.0, 160.0);
/// Everything is over then.
pub(crate) const LONGEST: f64 = 420.0;

impl Curve {
    fn at(self, time: f64) -> f64 {
        let Self(x1, y1, x2, y2) = self;
        let on = |a: f64, b: f64, t: f64| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // x only grows, so half of what is left can always be thrown away.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..24 {
            let middle = f64::midpoint(low, high);
            if on(x1, x2, middle) < time {
                low = middle;
            } else {
                high = middle;
            }
        }
        on(y1, y2, f64::midpoint(low, high))
    }
}

impl Way {
    /// How far it is `past` ms after the start, from 0 to 1.
    pub fn at(&self, past: f64) -> f64 {
        let part = ((past - self.wait) / self.time).clamp(0.0, 1.0);
        match self.curve {
            Some(curve) if part > 0.0 && part < 1.0 => curve.at(part),
            _ => part,
        }
    }
}

pub(crate) fn mix(from: f64, to: f64, part: f64) -> f64 {
    (to - from).mul_add(part, from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_begins_and_ends_where_it_should() {
        for way in [ROW, ROW_TALL, SWEEP, LIGHT, GLOW_TALL, GLOW_GOES_TALL, FADE] {
            assert_eq!((way.at(0.0), way.at(LONGEST)), (0.0, 1.0), "{way:?}");
            let steps: Vec<f64> = (0..=42)
                .map(|step| way.at(f64::from(step) * 10.0))
                .collect();
            assert!(steps.is_sorted(), "{way:?} goes back");
        }
        assert_eq!(GLOW_TALL.at(160.0), 0.0);
        assert!((GLOW_TALL.at(260.0) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_curve_goes_where_a_browser_goes() {
        // `ease` of CSS, whose values are well known.
        let ease = Curve(0.25, 0.1, 0.25, 1.0);
        for (time, expected) in [(0.25, 0.4085), (0.5, 0.8024), (0.75, 0.9605)] {
            assert!(
                (ease.at(time) - expected).abs() < 0.001,
                "{time}: {}",
                ease.at(time)
            );
        }
    }
}
