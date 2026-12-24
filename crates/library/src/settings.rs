//! The six settings for taste (D21).

/// How long Watch Later keeps a video (D32).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WatchLater {
    #[default]
    UntilRemoved,
    ThirtyDays,
}

/// All six, each with its default until he changes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Independent switches, not one state.
pub struct Settings {
    pub endless: bool,
    /// Lists show words instead of pictures (D69).
    pub quiet: bool,
    pub comments: bool,
    pub sponsorblock: bool,
    pub dearrow: bool,
    pub watch_later: WatchLater,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            endless: true,
            quiet: false,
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
    Quiet(bool),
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
            Self::Quiet(on) => ("quiet", switch(on)),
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
            ("quiet", ON | OFF) => self.quiet = value == ON,
            ("comments", ON | OFF) => self.comments = value == ON,
            ("sponsorblock", ON | OFF) => self.sponsorblock = value == ON,
            ("dearrow", ON | OFF) => self.dearrow = value == ON,
            ("watch_later", "until_removed") => self.watch_later = WatchLater::UntilRemoved,
            ("watch_later", "thirty_days") => self.watch_later = WatchLater::ThirtyDays,
            _ => {}
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use jiff::Timestamp;
    use tempfile::tempdir;

    use super::*;
    use crate::{Library, rows::Write};

    /// A later version of the app can add a setting, or another value for one, without a new
    /// version of the file. This one then meets rows that it does not know.
    #[test]
    fn a_setting_of_a_later_app_is_passed_over_and_kept() {
        let folder = tempdir().unwrap();
        let open = || Library::open(folder.path(), Timestamp::UNIX_EPOCH).unwrap();
        let (library, _) = open();
        let later = [
            Write::setting("not_known_here", "on"),
            Write::setting("quiet", "at_night"),
        ];
        library.store().save(&later).unwrap();
        drop(library);

        let (library, trouble) = open();
        assert_eq!(trouble, None);
        assert_eq!(library.settings().unwrap(), Settings::default());
        library.change(Setting::Comments(true)).unwrap();
        assert!(library.settings().unwrap().comments);
        let rows: i64 = library
            .ask(|truth| truth.query_row("SELECT count(*) FROM setting", [], |row| row.get(0)))
            .unwrap();
        assert_eq!(rows, 3, "the later app finds its settings again");
    }
}
