//! The moments of a video: small pictures of what it shows at a second, many on one sheet.
//!
//! YouTube describes the sheets in one line of text, and `docs/youtube.md` says how to read it. A strip of moments
//! needs some of the sheets, and [`crate::YouTube::picture`] gets them.

/// One line of the description: the same pictures again in another size.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Level {
    height: u32,
    pictures: u32,
    columns: u32,
    rows: u32,
    /// Between two pictures. Missing when they are spread over the whole video.
    step_ms: Option<u32>,
    /// With `$M` where the number of the sheet belongs.
    sheets: String,
}

/// Every picture that YouTube has of a video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moments {
    levels: Vec<Level>,
    length_ms: u32,
}

/// One picture, and the place on its sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment {
    /// The place in the video that it shows, exactly.
    pub at_ms: u32,
    /// The address of the sheet. Moments that lie close together share one.
    pub sheet: String,
    column: u32,
    row: u32,
    columns: u32,
    rows: u32,
}

impl Moment {
    /// Where the picture lies on its sheet: left, top, width, height.
    ///
    /// It takes the true size of the sheet. The description says 159 where the pictures are 160 wide.
    #[must_use]
    pub const fn area(&self, sheet: (u32, u32)) -> (u32, u32, u32, u32) {
        let (width, height) = (sheet.0 / self.columns, sheet.1 / self.rows);
        (self.column * width, self.row * height, width, height)
    }
}

impl Level {
    fn read(line: &str, number: usize, address: &str) -> Option<Self> {
        let parts: Vec<&str> = line.splitn(8, '#').collect();
        let [_, height, pictures, columns, rows, step, name, signature] = parts[..] else {
            return None;
        };
        let above_zero = |text: &str| text.parse::<u32>().ok().filter(|number| *number > 0);
        let start = address
            .replace("$L", &number.to_string())
            .replace("$N", name);
        let and = if start.contains('?') { '&' } else { '?' };
        Some(Self {
            height: above_zero(height)?,
            pictures: above_zero(pictures)?,
            columns: above_zero(columns)?,
            rows: above_zero(rows)?,
            step_ms: above_zero(step),
            sheets: format!("{start}{and}sigh={signature}"),
        })
    }

    /// The picture that shows a place, or the last one before it.
    fn at(&self, at_ms: u32, length_ms: u32) -> Moment {
        let place = |n: u32| match self.step_ms {
            Some(step) => u64::from(n) * u64::from(step),
            None => u64::from(n) * u64::from(length_ms) / u64::from(self.pictures),
        };
        let guess = match self.step_ms {
            Some(step) => u64::from(at_ms / step),
            None => u64::from(at_ms) * u64::from(self.pictures) / u64::from(length_ms.max(1)),
        };
        let mut n = u32::try_from(guess)
            .unwrap_or(u32::MAX)
            .min(self.pictures - 1);
        // YouTube counts one too many at times, and that one is black.
        while n > 0 && place(n) >= u64::from(length_ms) {
            n -= 1;
        }
        let on_a_sheet = self.columns * self.rows;
        let place = u32::try_from(place(n)).unwrap_or(u32::MAX);
        Moment {
            at_ms: place,
            sheet: self.sheets.replace("$M", &(n / on_a_sheet).to_string()),
            column: n % on_a_sheet % self.columns,
            row: n % on_a_sheet / self.columns,
            columns: self.columns,
            rows: self.rows,
        }
    }
}

impl Moments {
    /// Reads the description that [`crate::Known::moments`] holds. `None` when YouTube changed it: the time bar has no
    /// pictures then.
    #[must_use]
    pub fn read(description: &str, seconds: u32) -> Option<Self> {
        let mut parts = description.split('|');
        let address = parts
            .next()
            .filter(|address| address.starts_with("https://"))?;
        let levels: Option<Vec<Level>> = parts
            .enumerate()
            .map(|(number, line)| Level::read(line, number, address))
            .collect();
        let levels = levels.filter(|levels| !levels.is_empty() && seconds > 0)?;
        Some(Self {
            levels,
            length_ms: seconds.saturating_mul(1000),
        })
    }

    /// The smallest size that is at least this high, or the largest one there is.
    fn level(&self, height: u32) -> &Level {
        let largest = self.levels.iter().max_by_key(|level| level.height);
        self.levels
            .iter()
            .filter(|level| level.height >= height)
            .min_by_key(|level| level.height)
            .or(largest)
            .unwrap_or(&self.levels[0])
    }

    /// The picture that shows this place, at least this many rows high when YouTube has it.
    #[must_use]
    pub fn at(&self, at_ms: u32, height: u32) -> Moment {
        self.level(height).at(at_ms, self.length_ms)
    }

    /// So many moments, evenly over the whole video, each from the middle of its share.
    #[must_use]
    pub fn strip(&self, count: u32, height: u32) -> Vec<Moment> {
        let level = self.level(height);
        (0..count)
            .map(|n| {
                let middle =
                    (u64::from(n) * 2 + 1) * u64::from(self.length_ms) / (u64::from(count) * 2);
                level.at(u32::try_from(middle).unwrap_or(u32::MAX), self.length_ms)
            })
            .collect()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const LINE: &str = "https://i.invalid/sb/x/storyboard3_L$L/$N.jpg?sqp=q|48#27#100#10#10#0#default#rs$A|79#45#121#10#10#5000#M$M#rs$B|159#90#121#5#5#5000#M$M#rs$C";

    #[test]
    fn a_place_leads_to_a_sheet_and_a_cell() {
        let moments = Moments::read(LINE, 597).unwrap();
        let moment = moments.at(137_000, 90);
        // Picture 27 is the third of the first row on the second sheet.
        assert_eq!(moment.at_ms, 135_000);
        assert_eq!(
            moment.sheet,
            "https://i.invalid/sb/x/storyboard3_L2/M1.jpg?sqp=q&sigh=rs$C"
        );
        assert_eq!(moment.area((800, 450)), (320, 0, 160, 90));
    }

    #[test]
    fn the_last_picture_is_not_the_black_one() {
        let moments = Moments::read(LINE, 597).unwrap();
        assert_eq!(moments.at(600_000, 90).at_ms, 595_000);
        assert_eq!(moments.at(u32::MAX, 90).at_ms, 595_000);
        // Of 121 pictures the last would show second 600, where nothing is.
        let short = Moments::read(LINE, 595).unwrap();
        assert_eq!(short.at(595_000, 90).at_ms, 590_000);
    }

    #[test]
    fn a_strip_shows_the_whole_video() {
        let moments = Moments::read(LINE, 600).unwrap();
        let places: Vec<_> = moments
            .strip(10, 90)
            .iter()
            .map(|moment| moment.at_ms)
            .collect();
        assert_eq!(
            places,
            [30, 90, 150, 210, 270, 330, 390, 450, 510, 570].map(|at| at * 1000)
        );
        assert!(moments.strip(0, 90).is_empty());
    }

    #[test]
    fn the_size_is_the_next_larger_one_or_the_largest() {
        let moments = Moments::read(LINE, 597).unwrap();
        let level = |height| moments.at(0, height).sheet.contains("_L2/");
        assert!(!level(45) && level(46) && level(2000));
    }

    #[test]
    fn a_very_short_video_has_pictures_without_a_step() {
        let line = LINE.split('|').take(2).collect::<Vec<_>>().join("|");
        let moments = Moments::read(&line, 6).unwrap();
        let moment = moments.at(3000, 90);
        assert_eq!(
            (moment.at_ms, moment.area((480, 270))),
            (3000, (0, 135, 48, 27))
        );
        assert!(moment.sheet.ends_with("_L0/default.jpg?sqp=q&sigh=rs$A"));
    }

    #[test]
    fn another_shape_is_no_strip() {
        for line in [
            "",
            "https://i.invalid/x",
            "https://i.invalid/x|1#2#3",
            "x|48#27#100#10#10#0#d#s",
        ] {
            assert_eq!(Moments::read(line, 597), None, "{line}");
        }
        assert_eq!(Moments::read(&LINE.replace("#5#5#", "#0#5#"), 597), None);
        assert_eq!(Moments::read(LINE, 0), None);
    }
}
