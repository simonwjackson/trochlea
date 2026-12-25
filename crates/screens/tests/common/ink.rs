//! Whether every line of words stands where the layout put it, on the finished picture.

use image::RgbaImage;
use trochlea_screens::{
    layout::{Font, Window, measure},
    list::list,
    pages::{Act, Shown, View},
    pieces::Words,
    say::say,
};

/// A line of words that he must be able to read.
#[derive(Debug)]
struct Line {
    text: String,
    x: f64,
    y: f64,
    size: f64,
    font: Font,
}

fn lines(words: &Words) -> impl Iterator<Item = Line> + '_ {
    words.lines.iter().enumerate().map(|(i, text)| Line {
        text: text.clone(),
        x: words.x,
        y: (i as f64).mul_add(words.lead, words.y),
        size: words.size,
        font: words.font,
    })
}

/// Everything between these two heights, and the lines in it.
fn expected(shown: &Shown, window: &Window, rolled: f64) -> (f64, f64, Vec<Line>) {
    match &shown.view {
        View::Saying(saying) => {
            let said = say::<Act>(saying, window);
            let all = said.words.iter().flat_map(lines).map(|line| Line {
                y: line.y + said.scale.top,
                ..line
            });
            // Where a page goes on, words sink into the dark at its foot.
            let sink = if rolled + 1.0 < said.rolls() {
                40.0
            } else {
                0.0
            };
            (
                said.scale.top,
                said.scale.top + said.height - sink,
                all.collect(),
            )
        }
        View::List { content, lit } => {
            let listed = list(content, window, *lit);
            let rows = listed.rows.iter().flat_map(|row| {
                let runs = if row.on { &row.shining } else { &row.waiting };
                runs.runs.iter().map(move |run| Line {
                    text: run.text.clone(),
                    x: row.x + run.x,
                    y: (run.line as f64).mul_add(runs.lead, row.y),
                    size: runs.size,
                    font: run.font,
                })
            });
            let other = listed.days.iter().chain(&listed.nothing).flat_map(lines);
            let more = listed.more.iter().map(|more| Line {
                text: more.text.clone(),
                x: more.x,
                y: more.middle - 0.35 * more.size,
                size: more.size,
                font: more.font,
            });
            // At the foot, words sink into the dark, as long as something follows.
            let goes_on = rolled + 1.0 < listed.length - listed.bottom;
            (
                listed.top,
                listed.bottom - if goes_on { 40.0 } else { 0.0 },
                rows.chain(other).chain(more).collect(),
            )
        }
        View::Videos(_) | View::Watching(_) | View::Nothing => (0.0, 0.0, Vec::new()),
    }
}

fn is_ink(pixel: &image::Rgba<u8>) -> bool {
    pixel[0] > 90 && pixel[0].abs_diff(pixel[2]) < 40
}

/// Words that come nearer to the cut, or to the edge of the window, than their capitals are high (D67).
pub fn crowded(shown: &Shown, window: &Window) -> Vec<String> {
    let (.., lines) = expected(shown, window, 0.0);
    let cut = match &shown.view {
        View::Saying(saying) => {
            let said = say::<Act>(saying, window);
            let half = said.scale.cut / 2.0;
            let rolls = said.rolls();
            Some(move |y: f64| said.cut.at((y - said.scale.top - rolls).max(0.0)) - half)
        }
        _ => None,
    };
    let near = |line: &Line| {
        // The guide keeps its 13 px at the edge of a narrow window, also when large text asks for a little more.
        let most = if cut.is_some() { f64::INFINITY } else { 13.0 };
        let need = (0.7 * line.size).max(10.0).min(most) - 0.1;
        let end = line.x + measure(&line.text, line.size, line.font);
        let edge = cut.as_ref().map_or(window.width, |cut| cut(line.y));
        let room = edge - end;
        (room < need).then(|| {
            format!(
                "“{}” has {room:.1} px beside it, and needs {need:.1}",
                line.text
            )
        })
    };
    lines.iter().filter_map(near).collect()
}

/// The lines that do not stand where they should, each with what is wrong.
///
/// `rolled`: how far the page is rolled.
pub fn misplaced(
    seen: &RgbaImage,
    shown: &Shown,
    window: &Window,
    pixels: f64,
    rolled: f64,
) -> Vec<String> {
    let (mut top, bottom, mut lines) = expected(shown, window, rolled);
    if rolled > 0.0 {
        lines.iter_mut().for_each(|line| line.y -= rolled);
        // What rolls away in a list sinks into the dark behind its head.
        if let View::List { content, lit } = &shown.view {
            top = list(content, window, *lit).head.bottom + 10.0;
        }
    }
    let mut wrong = Vec::new();
    let mut looked = 0;
    for line in lines {
        let Line {
            text,
            x,
            y,
            size,
            font,
        } = &line;
        let capitals = 0.7 * size;
        if text.trim().is_empty() || *y < top || y + capitals > bottom {
            continue;
        }
        looked += 1;
        let width = measure(text, *size, *font);
        let to = |v: f64| (v * pixels).round().max(0.0) as u32;
        // Where ink is, in the box of its capitals and 3 px around it.
        let (x0, x1) = (to(x - 3.0), to(x + width + 3.0).min(seen.width()));
        let (y0, y1) = (to(y - 3.0), to(y + capitals + 3.0).min(seen.height()));
        let ink = |x: u32, y: u32| is_ink(seen.get_pixel(x, y));
        let columns: Vec<u32> = (x0..x1).filter(|x| (y0..y1).any(|y| ink(*x, y))).collect();
        let (Some(first), Some(last)) = (columns.first(), columns.last()) else {
            wrong.push(format!("“{text}” is not there"));
            continue;
        };
        let (first, last) = (f64::from(*first) / pixels, f64::from(*last + 1) / pixels);
        // Letters have some air of their own, and a toolkit moves some of them closer together: up to 2 %.
        if (first - x).abs() > 0.12 * size + 0.5 {
            wrong.push(format!("“{text}” begins at {first:.1} and not at {x:.1}"));
        }
        if last > x + width + 0.5 || last < x + width * 0.96 - 0.25 * size {
            wrong.push(format!(
                "“{text}” ends at {last:.1} and not at {:.1}",
                x + width
            ));
        }
        // Letters stand on the line where the ink ends all at once. Only the tails of g, p and y go on below it.
        let across = |y: u32| (x0..x1).filter(|x| ink(*x, y)).count() as i64;
        let foot = y + capitals;
        let low = (y0..y1 - 2)
            .max_by_key(|y| across(*y) - across(*y + 2))
            .unwrap_or(0)
            + 1;
        if (f64::from(low) / pixels - foot).abs() > 1.3 {
            let foot = foot * pixels;
            wrong.push(format!("“{text}” stands on {low} and not on {foot:.1}"));
        }
    }
    if looked == 0
        && !matches!(
            shown.view,
            View::Videos(_) | View::Watching(_) | View::Nothing | View::List { lit: None, .. }
        )
    {
        wrong.push("there are no words".to_owned());
    }
    wrong
}
