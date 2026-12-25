//! Every size in the app, from the width and the height of the window and from nothing else.
//!
//! Two screens anchor the scale: 450 x 995 (step 0) and 1280 x 800 (step 1). Everything in between, and up to step 1.7, lies
//! on a straight line through those two. The smaller of the two axes decides, so a low window gets small type even when it
//! is wide.

/// The cut leans back, `\`, 8 degrees from upright: for every px down, x moves by this much. The tangent of 8 degrees.
///
/// This is the only place where the lean is written. The page, Play, the strip in the player, its handle and the pause sign
/// all take it from here.
pub const CUT: f64 = 0.140_540_834_702_391_45;
/// How far the cut leans, without the direction.
pub const SLOPE: f64 = CUT.abs();

/// Asap: capitals, the tallest letters and the tails, as parts of the type size.
pub const CAP: f64 = 0.70;
pub(crate) const UP: f64 = 0.785;
pub const DOWN: f64 = 0.212;

/// What the page is made for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub width: f64,
    pub height: f64,
    /// The text size that the system asks for, 1 to 1.6.
    pub large: f64,
    /// What the system covers above and below: the status bar and the gesture bar.
    pub top: f64,
    pub bottom: f64,
    /// One line above the first page, such as "No network". It takes its room from the window, not from the page.
    pub notice: bool,
}

impl Window {
    /// A window that nothing covers, with text of the usual size.
    #[must_use]
    pub const fn new(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            large: 1.0,
            top: 0.0,
            bottom: 0.0,
            notice: false,
        }
    }
}

/// A size of text, and how far its lines are apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Text {
    pub size: f64,
    pub lead: f64,
}

/// The distances around the words of the video in the light. All run from capital to capital.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Words {
    /// From its picture to its title.
    pub top: f64,
    /// From the last word to the next row: clearly more, so that the words belong to their picture.
    pub low: f64,
    pub between: f64,
    pub plate: f64,
    pub act: f64,
}

/// All sizes of a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub bottom: f64,
    pub step: f64,
    pub large: f64,
    /// The words in focus stand in one row, with what he can do beside them.
    pub beside: bool,
    /// The side margin.
    pub pad: f64,
    pub right: f64,
    /// The upright gap between two pictures.
    pub gut: f64,
    pub title: Text,
    pub focus: Text,
    pub fact: Text,
    pub icon: f64,
    /// The strip with the four tools.
    pub foot: f64,
    /// The dark on both sides of the one cut, with its thin line in the middle.
    pub cut: f64,
    /// What the lit picture may get on top of its own place and that of its title.
    pub(crate) grow: f64,
    pub(crate) words: Words,
}

/// The room around letters: the height of the capitals, never under 10 px. Every distance to text starts here (D67).
#[must_use]
pub const fn room(size: f64) -> f64 {
    (CAP * size).max(10.0)
}

impl Scale {
    /// A tall window that is at least this wide is a tablet, or a screen that was turned. Its page is seen at once, and a lit
    /// picture does not take the full width.
    pub(crate) const fn is_upright(&self) -> bool {
        self.width >= 800.0
    }

    /// How high Play is.
    #[must_use]
    pub const fn plate(&self) -> f64 {
        self.words.plate
    }

    #[must_use]
    pub fn of(window: &Window) -> Self {
        let Window {
            width,
            height,
            large,
            bottom,
            ..
        } = *window;
        let notice = match (window.notice, window.top > 0.0) {
            (false, _) => 0.0,
            (true, true) => 36.0,
            (true, false) => 44.0,
        };
        let step = ((width - 450.0) / 830.0)
            .min((height - 400.0) / 400.0)
            .clamp(0.0, 1.7);
        let at = |small: f64, wide: f64| small + (wide - small) * step;
        let (title, fact) = (at(13.5, 15.5) * large, at(14.0, 16.0) * large);
        let focus = at(18.0, 27.0) * large.min(1.35);
        let beside = width >= 900.0 * large;
        Self {
            width,
            height,
            top: window.top + notice,
            bottom,
            step,
            large,
            beside,
            // With large text it grows, so that the lit title keeps the height of its capitals to the edge.
            pad: at(13.0, 20.0).max(CAP * focus),
            right: at(10.0, 14.0),
            gut: at(3.0, 4.0),
            title: Text {
                size: title,
                lead: title * 1.155,
            },
            focus: Text {
                size: focus,
                lead: focus * if beside { 1.18 } else { 1.11 },
            },
            fact: Text {
                size: fact,
                lead: fact * 1.25,
            },
            icon: at(22.0, 24.0),
            foot: 48.0,
            cut: at(6.0, 7.0),
            grow: at(18.0, 20.0),
            words: Words {
                top: (room(focus) * 1.18).max(15.0),
                low: at(26.0, 30.0),
                between: at(15.4, 19.0) * large.min(1.2),
                plate: at(40.0, 44.0) * large.min(1.25),
                act: at(17.0, 18.0),
            },
        }
    }
}

/// The place of the titles under a row of pictures.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slot {
    pub above: f64,
    pub letters: f64,
    pub all: f64,
}

/// Above a title its own room; below it half as much again, so it belongs to its picture.
pub(crate) fn slot(text: Text, lines: u8) -> Slot {
    let need = room(text.size);
    // 0.75: a screen puts letters on whole pixels.
    let above = need + (UP - CAP) * text.size + 0.75;
    let letters = CAP * text.size + f64::from(lines - 1) * text.lead + DOWN * text.size;
    Slot {
        above,
        letters,
        all: (above + letters + 1.5 * need + 1.75).ceil(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cut_leans_eight_degrees() {
        assert!((CUT - 8f64.to_radians().tan()).abs() < 1e-15);
    }

    #[test]
    fn the_side_margin_grows_only_with_large_text() {
        let pad = |width, height, large| {
            Scale::of(&Window {
                large,
                ..Window::new(width, height)
            })
            .pad
        };
        assert!(pad(450.0, 995.0, 1.0) == 13.0 && pad(1280.0, 800.0, 1.0) == 20.0);
        // 18 px x 1.35 is the largest title on a phone.
        assert!((pad(450.0, 995.0, 1.6) - 0.7 * 18.0 * 1.35).abs() < 1e-9);
    }

    #[test]
    fn two_screens_anchor_the_scale() {
        let (phone, desktop) = (
            Scale::of(&Window::new(450.0, 995.0)),
            Scale::of(&Window::new(1280.0, 800.0)),
        );
        assert!((phone.step, desktop.step) == (0.0, 1.0));
        assert!((phone.title.size - 13.5).abs() < 1e-9 && (desktop.title.size - 15.5).abs() < 1e-9);
        // A low window gets small type even when it is wide.
        assert!(Scale::of(&Window::new(1280.0, 400.0)).step == 0.0);
        assert!(Scale::of(&Window::new(4000.0, 3000.0)).step == 1.7);
    }
}
