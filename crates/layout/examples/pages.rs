//! Our pages against those of the design guide's JavaScript, and how long they take.
//!
//!     pages DAYS PICTURES EXPECTED-FOLDER [NEAR]
//!     pages DAY.JSON [ROUNDS]

#[path = "../tests/guide/mod.rs"]
mod guide;

use std::{
    collections::BTreeMap, error::Error, fs::File, io::BufReader, path::Path, time::Instant,
};

use guide::{differences, shapes, window};
use serde_json::Value;
use trochlea_layout::Day;

fn read(path: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_reader(BufReader::new(File::open(path)?))?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    match given.as_slice() {
        [days, pictures, expected, rest @ ..] => {
            let near = rest.first().map_or(Ok(0.5), |near| near.parse())?;
            compare(
                &read(Path::new(days))?,
                &read(Path::new(pictures))?,
                Path::new(expected),
                near,
            )
        }
        [day, rest @ ..] => time(
            &read(Path::new(day))?,
            rest.first().map_or(Ok(5), |rounds| rounds.parse())?,
        ),
        [] => Err("pages DAYS PICTURES EXPECTED-FOLDER [NEAR], or pages DAY.JSON [ROUNDS]".into()),
    }
}

/// Prints places and numbers, never a title.
fn compare(
    days: &Value,
    pictures: &Value,
    expected: &Path,
    near: f64,
) -> Result<(), Box<dyn Error>> {
    let days = days.as_array().ok_or("the days are a list")?;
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
            let start = Instant::now();
            let page = Day::new(shapes(day, pictures))
                .page(&window(&guides["view"]))
                .ok_or("no page")?;
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            let found = differences(&page, &guides["days"][n], near);
            let most = found.iter().filter_map(|one| one.by).fold(0.0, f64::max);
            println!(
                "{size} day {n}: {ms:.1} ms, {} differences, the largest {most:.3}",
                found.len()
            );
            pages += 1;
            other += usize::from(!found.is_empty());
            // Which kinds of places, and one of each.
            let mut kinds: BTreeMap<String, (usize, &guide::Difference)> = BTreeMap::new();
            for one in &found {
                let kind: Vec<&str> = one
                    .place
                    .split('.')
                    .filter(|part| part.parse::<u32>().is_err())
                    .collect();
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
    }
    println!("{pages} pages, {other} with differences of {near} px or more");
    Ok(())
}

/// The first page of a day, and then the same for a window of another size, in ms: the median of some rounds.
fn time(known: &Value, rounds: usize) -> Result<(), Box<dyn Error>> {
    let sizes = known["sizes"].as_object().ok_or("the sizes have names")?;
    for (size, guides) in sizes {
        let window = window(&guides["view"]);
        let (mut first, mut next) = (Vec::new(), Vec::new());
        for _ in 0..rounds.max(1) {
            let day = Day::new(shapes(&known["day"], &known["pictures"]));
            let start = Instant::now();
            day.page(&window).ok_or("no page")?;
            first.push(start.elapsed().as_secs_f64() * 1000.0);
            let wider = trochlea_layout::Window {
                width: window.width + 7.0,
                ..window
            };
            let start = Instant::now();
            day.page(&wider).ok_or("no page")?;
            next.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let middle = |all: &mut Vec<f64>| {
            all.sort_by(f64::total_cmp);
            all[all.len() / 2]
        };
        println!(
            "{size}: first {:.1} ms, 7 px wider {:.1} ms",
            middle(&mut first),
            middle(&mut next)
        );
    }
    Ok(())
}
