//! The quiet line under the title of a video in a list: the day, when it begins here, and then whose it is and how old.
//!
//! The first page has no such line. In a list he looks for something, so it says what he compares.

use serde::{Deserialize, Serialize};

use crate::letters::{Font, measure};

/// What the line may say. Everything may be empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Says {
    /// The first video of a day says the day, such as "17 December".
    pub day: String,
    /// Whose it is.
    pub who: String,
    pub age: String,
}

/// The line as it is drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Under {
    /// In bold letters, 0.6 of the type size before the rest.
    pub day: String,
    pub text: String,
}

impl Says {
    /// What fits. The name of the channel gives way first: day and age are what he compares.
    pub(crate) fn within(&self, size: f64, width: f64) -> Under {
        let (strong, wide) = (
            |text: &str| measure(text, size, Font::Strong),
            |text: &str| measure(text, size, Font::Text),
        );
        let day: &str = if strong(&self.day) > width {
            short_day(&self.day)
        } else {
            &self.day
        };
        let left = width
            - if day.is_empty() {
                0.0
            } else {
                strong(day) + 0.6 * size
            };
        let end = if self.age.is_empty() || self.who.is_empty() {
            self.age.clone()
        } else {
            format!(", {}", self.age)
        };
        let whole = format!("{}{end}", self.who);
        let text = if wide(&whole) <= left {
            whole
        } else {
            let mut who = self.who.as_str();
            while !who.is_empty() && wide(&format!("{who}…{end}")) > left {
                let mut letters = who.chars();
                letters.next_back();
                who = letters
                    .as_str()
                    .trim_end_matches(|letter: char| letter.is_whitespace() || letter == ',');
            }
            if who.chars().count() > 2 {
                format!("{who}…{end}")
            } else if wide(&self.age) <= left {
                self.age.clone()
            } else {
                String::new()
            }
        };
        Under {
            day: day.to_owned(),
            text,
        }
    }
}

/// "17 December" becomes "17 Dec".
fn short_day(day: &str) -> &str {
    let Some((number, month)) = day.split_once(' ') else {
        return day;
    };
    let plain = |text: &str| text.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    if is_number && plain(month) && month.len() > 3 {
        &day[..number.len() + 4]
    } else {
        day
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(day: &str, who: &str, age: &str) -> Says {
        let [day, who, age] = [day, who, age].map(str::to_owned);
        Says { day, who, age }
    }

    #[test]
    fn d69_the_name_gives_way_before_the_day_and_the_age() {
        let line = says("17 December", "The Drafting Floor", "3 weeks");
        let wide = line.within(14.0, 400.0);
        assert_eq!(
            (wide.day.as_str(), wide.text.as_str()),
            ("17 December", "The Drafting Floor, 3 weeks")
        );
        let narrow = line.within(14.0, 190.0);
        assert!(
            narrow.day == "17 December" && narrow.text.ends_with("…, 3 weeks"),
            "{narrow:?}"
        );
        assert_eq!(line.within(14.0, 60.0).day, "17 Dec");
        // Two letters of a name say nothing.
        assert_eq!(
            says("", "The Drafting Floor", "3 weeks")
                .within(14.0, 62.0)
                .text,
            "3 weeks"
        );
    }

    #[test]
    fn a_line_says_nothing_when_there_is_nothing() {
        let line = Says::default().within(14.0, 100.0);
        assert!(line.day.is_empty() && line.text.is_empty());
        assert_eq!(says("", "", "9 years").within(14.0, 100.0).text, "9 years");
    }
}
