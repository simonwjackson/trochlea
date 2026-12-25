//! Our pages against those of the design guide's JavaScript, and how long they take.
//!
//!     pages DAYS PICTURES EXPECTED-FOLDER [days|large|few|marked]
//!     pages lists PICTURES LISTS.JSON
//!     pages DAY.JSON [ROUNDS]
//!     pages busy DAY.JSON ROUNDS

#[path = "../tests/guide/mod.rs"]
mod guide;

use std::{collections::BTreeMap, error::Error, fs::File, io::BufReader, path::Path};

use guide::{differences, shapes, window};
use serde_json::Value;
use trochlea_layout::{Area, Day, Face, List, Shape, Side};

fn read(path: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_reader(BufReader::new(File::open(path)?))?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    match given.as_slice() {
        [busy, day, rounds] if busy == "busy" => {
            time(&read(Path::new(day))?, rounds.parse()?, true)
        }
        [lists, pictures, expected] if lists == "lists" => {
            compare_lists(&read(Path::new(pictures))?, &read(Path::new(expected))?)
        }
        [days, pictures, expected, rest @ ..] => compare(
            &read(Path::new(days))?,
            &read(Path::new(pictures))?,
            Path::new(expected),
            rest.first().map_or("days", String::as_str),
        ),
        [day, rest @ ..] => time(
            &read(Path::new(day))?,
            rest.first().map_or(Ok(5), |rounds| rounds.parse())?,
            false,
        ),
        [] => Err("pages DAYS PICTURES EXPECTED-FOLDER [KIND], or pages DAY.JSON [ROUNDS]".into()),
    }
}

/// The days as the guide laid them out: all of them, the first with one to eleven videos, or the first with some videos that he
/// refused and some that open in the browser.
fn variants(days: &[Value], kind: &str) -> Result<Vec<Value>, Box<dyn Error>> {
    let first = days.first().and_then(Value::as_array).ok_or("no day")?;
    let marked = |refused: [usize; 2], browser: [usize; 2]| {
        let mut day = first.clone();
        for i in refused {
            day[i]["state"] = "refused".into();
        }
        for i in browser {
            day[i]["state"] = "browser".into();
        }
        Value::Array(day)
    };
    match kind {
        "days" | "large" => Ok(days.to_vec()),
        "few" => Ok((1..=11)
            .map(|n| Value::Array(first[..n].to_vec()))
            .collect()),
        "marked" => Ok(vec![marked([0, 4], [2, 7]), marked([1, 11], [0, 5])]),
        _ => Err("days, large, few or marked".into()),
    }
}

/// Prints places and numbers, never a title.
fn compare(
    days: &Value,
    pictures: &Value,
    expected: &Path,
    kind: &str,
) -> Result<(), Box<dyn Error>> {
    let near = 0.5;
    let days = days.as_array().ok_or("the days are a list")?;
    let days = &variants(days, kind)?;
    let mut files: Vec<_> = std::fs::read_dir(expected)?.collect::<Result<_, _>>()?;
    files.sort_by_key(std::fs::DirEntry::path);
    let mut pages = 0;
    let mut other = 0;
    for file in files {
        let guides = read(&file.path())?;
        if guides["view"].is_null() {
            continue;
        }
        let size = file
            .path()
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for (n, day) in days.iter().enumerate() {
            let day = Day::new(shapes(day, pictures));
            let start = on_core()?;
            let page = day.page(&window(&guides["view"])).ok_or("no page")?;
            let ms = on_core()? - start;
            let found = differences(&page, &guides["days"][n], near);
            let most = found.iter().filter_map(|one| one.by).fold(0.0, f64::max);
            println!(
                "{size} day {n}: {ms:.1} ms, {} differences, the largest {most:.3}",
                found.len()
            );
            pages += 1;
            other += usize::from(!found.is_empty());
            tell(&found);
        }
    }
    println!("{pages} pages, {other} with differences of {near} px or more");
    Ok(())
}

/// Which kinds of places are different, and one of each. Never a title.
fn tell(found: &[guide::Difference]) {
    let mut kinds: BTreeMap<String, (usize, &guide::Difference)> = BTreeMap::new();
    for one in found {
        let words = one.place.split('.');
        let kind: Vec<&str> = words.filter(|part| part.parse::<u32>().is_err()).collect();
        kinds.entry(kind.join(".")).or_insert((0, one)).0 += 1;
    }
    for (kind, (count, one)) in kinds {
        match one.by {
            Some(_) => println!(
                "    {kind} x {count}, such as {}: {} for {}",
                one.place, one.ours, one.guides
            ),
            None => println!("    {kind} x {count}, such as {}: another text", one.place),
        }
    }
}

/// Lists against the guide's, and how long a load and a light take.
fn compare_lists(pictures: &Value, lists: &Value) -> Result<(), Box<dyn Error>> {
    let lists = lists.as_array().ok_or("the lists are a list")?;
    let mut other = 0;
    for guides in lists {
        let found = guide::lists::differences(guides, pictures, 0.5);
        let mut all = List::default();
        all.add(
            guide::lists::videos(&guides["given"], pictures)
                .into_iter()
                .take(20)
                .collect(),
        );
        let start = on_core()?;
        let mut shelf = all.shelf(&window(&guides["view"]), false, None);
        let middle = on_core()?;
        for i in 0..all.len() {
            all.light(&mut shelf, i, Side::Below).ok_or("no light")?;
        }
        let end = on_core()?;
        println!(
            "{} {} {}: {} differences; 20 videos {:.1} ms, a light {:.1} ms",
            guides["kind"],
            guides["size"],
            guides["view"]["large"],
            found.len(),
            middle - start,
            (end - middle) / all.len() as f64
        );
        other += usize::from(!found.is_empty());
        tell(&found);
    }
    println!(
        "{} lists, {other} with differences of 0.5 px or more",
        lists.len()
    );
    Ok(())
}

/// A video whose picture has as many faces and words as those of real days: one or two faces, and one to six words.
fn crowded((n, mut video): (usize, Shape)) -> Shape {
    // Places that look thrown, but are the same every time.
    let thrown = |k: usize| ((n * 7 + k * 5) % 17) as f64 / 17.0;
    let area = |k: usize, wide: f64, high: f64| {
        let (left, top) = (thrown(k) * (1.0 - wide), thrown(k + 3) * (1.0 - high));
        Area {
            left,
            top,
            right: left + wide,
            bottom: top + high,
        }
    };
    let face = |k: usize| {
        let area = area(k, 0.13 + 0.05 * thrown(k + 1), 0.3 + 0.1 * thrown(k + 2));
        Face {
            area,
            eyes: area.top + 0.4 * (area.bottom - area.top),
        }
    };
    let word = |k: usize| {
        area(
            k + 5,
            0.1 + 0.2 * thrown(k + 4),
            0.07 + 0.08 * thrown(k + 6),
        )
    };
    video.picture.faces = (0..1 + n % 2).map(face).collect();
    video.picture.words = (0..1 + n % 6).map(word).collect();
    video
}

/// How long this thread was on a core so far, in ms. Other work on the machine does not count.
fn on_core() -> Result<f64, Box<dyn Error>> {
    let all = std::fs::read_to_string("/proc/thread-self/schedstat")?;
    let first = all.split(' ').next().ok_or("no time")?;
    Ok(first.parse::<f64>()? / 1e6)
}

/// The first page of a day with every light, and then the same for a window that is 7 px wider: the median of some rounds,
/// on one core.
fn time(known: &Value, rounds: usize, busy: bool) -> Result<(), Box<dyn Error>> {
    let videos = || {
        let videos = shapes(&known["day"], &known["pictures"]);
        if busy {
            videos.into_iter().enumerate().map(crowded).collect()
        } else {
            videos
        }
    };
    let pages = known["pages"].as_array().ok_or("the pages are a list")?;
    for guides in pages.iter().take(11) {
        let window = window(&guides["view"]);
        let wider = trochlea_layout::Window {
            width: window.width + 7.0,
            ..window
        };
        let [mut first, mut next, mut quick, mut cold] = [const { Vec::new() }; 4];
        for _ in 0..rounds.max(1) {
            let day = Day::new(videos());
            let start = on_core()?;
            let page = day.page(&window).ok_or("no page")?;
            let middle = on_core()?;
            day.page(&wider).ok_or("no page")?;
            first.push(middle - start);
            next.push(on_core()? - middle);
            let start = on_core()?;
            day.quick(&wider, Some(&page)).ok_or("no page")?;
            quick.push(on_core()? - start);
            let day = Day::new(videos());
            let start = on_core()?;
            day.quick(&window, None).ok_or("no page")?;
            cold.push(on_core()? - start);
        }
        for times in [&mut first, &mut next, &mut quick, &mut cold] {
            times.sort_by(f64::total_cmp);
        }
        let half = first.len() / 2;
        println!(
            "{}: first {:.1} ms (at best {:.1}), 7 px wider {:.1} ms ({:.1}), quick {:.1} ms ({:.1}), quick without a page {:.1} ms ({:.1})",
            guides["size"],
            first[half],
            first[0],
            next[half],
            next[0],
            quick[half],
            quick[0],
            cold[half],
            cold[0]
        );
    }
    Ok(())
}
