//! The five settings for taste (D21).

/// How long Watch Later keeps a video (D32).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WatchLater {
    #[default]
    UntilRemoved,
    ThirtyDays,
}

/// All five, each with its default until he changes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Five independent switches, not one state.
pub struct Settings {
    pub endless: bool,
    pub comments: bool,
    pub sponsorblock: bool,
    pub dearrow: bool,
    pub watch_later: WatchLater,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            endless: true,
            comments: false,
            sponsorblock: true,
            dearrow: false,
            watch_later: WatchLater::UntilRemoved,
        }
    }
}

/// One change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Endless(bool),
    Comments(bool),
    SponsorBlock(bool),
    DeArrow(bool),
    WatchLater(WatchLater),
}

const ON: &str = "on";
const OFF: &str = "off";

impl Setting {
    /// Its name and value in the file.
    pub(crate) const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Endless(on) => ("endless", switch(on)),
            Self::Comments(on) => ("comments", switch(on)),
            Self::SponsorBlock(on) => ("sponsorblock", switch(on)),
            Self::DeArrow(on) => ("dearrow", switch(on)),
            Self::WatchLater(WatchLater::UntilRemoved) => ("watch_later", "until_removed"),
            Self::WatchLater(WatchLater::ThirtyDays) => ("watch_later", "thirty_days"),
        }
    }
}

const fn switch(on: bool) -> &'static str {
    if on { ON } else { OFF }
}

impl Settings {
    /// Takes over one row of the file. What it does not know keeps its default.
    pub(crate) fn read(&mut self, name: &str, value: &str) {
        match (name, value) {
            ("endless", ON | OFF) => self.endless = value == ON,
            ("comments", ON | OFF) => self.comments = value == ON,
            ("sponsorblock", ON | OFF) => self.sponsorblock = value == ON,
            ("dearrow", ON | OFF) => self.dearrow = value == ON,
            ("watch_later", "until_removed") => self.watch_later = WatchLater::UntilRemoved,
            ("watch_later", "thirty_days") => self.watch_later = WatchLater::ThirtyDays,
            _ => {}
        }
    }
}
