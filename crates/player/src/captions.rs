//! Which caption stands on the picture at a place. Pure.

use trochlea_youtube::CaptionLine;

#[derive(Clone, Debug, Default)]
pub(crate) struct Captions {
    lines: Vec<CaptionLine>,
    shown: Option<String>,
}

impl Captions {
    pub fn new(lines: Vec<CaptionLine>) -> Self {
        Self { lines, shown: None }
    }

    /// Everything that is said at this place. Two people can speak at once.
    fn at(&self, at_ms: u32) -> Option<String> {
        let said: Vec<&str> = self
            .lines
            .iter()
            .filter(|line| (line.from_ms..line.to_ms).contains(&at_ms))
            .map(|line| line.text.as_str())
            .collect();
        (!said.is_empty()).then(|| said.join("\n"))
    }

    /// What to show from now on, when it is something else than before.
    pub fn change(&mut self, at_ms: u32) -> Option<Option<String>> {
        let said = self.at(at_ms);
        (said != self.shown).then(|| {
            self.shown.clone_from(&said);
            said
        })
    }

    /// Where the next line begins or this one ends.
    pub fn next(&self, at_ms: u32) -> Option<u32> {
        self.lines
            .iter()
            .flat_map(|line| [line.from_ms, line.to_ms])
            .filter(|edge| *edge > at_ms)
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_comes_once_and_goes() {
        let line = |from_ms, to_ms, text: &str| CaptionLine {
            from_ms,
            to_ms,
            text: text.to_owned(),
        };
        let mut captions = Captions::new(vec![
            line(1000, 3000, "Salt."),
            line(2000, 4000, "- Everywhere."),
        ]);
        assert_eq!(
            captions.change(500),
            None,
            "nothing was there, and nothing is"
        );
        assert_eq!(captions.next(500), Some(1000));
        assert_eq!(captions.change(1000), Some(Some("Salt.".to_owned())));
        assert_eq!(captions.change(1500), None);
        assert_eq!(
            captions.change(2500),
            Some(Some("Salt.\n- Everywhere.".to_owned()))
        );
        assert_eq!(captions.next(2500), Some(3000));
        assert_eq!(captions.change(9000), Some(None));
    }
}
