//! Prepares a folder of pictures, to compare the result with `docs/design/tools/prepare.py`.
//!
//! ```text
//! prepare FOLDER OUT      reads FOLDER/stills/*.jpg and FOLDER/moments/*.jpg
//! ```

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use trochlea_pictures::Finder;

fn pictures(folder: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|file| file.path());
    let mut files: Vec<PathBuf> = files
        .filter(|file| file.extension().is_some_and(|kind| kind == "jpg"))
        .collect();
    files.sort();
    files
}

fn main() -> Result<(), Box<dyn Error>> {
    let folders: Vec<PathBuf> = env::args().skip(1).map(PathBuf::from).collect();
    let [folder, out] = folders.as_slice() else {
        return Err("prepare FOLDER OUT".into());
    };
    let started = Instant::now();
    let finder = Finder::new()?;
    eprintln!("models read in {} ms", started.elapsed().as_millis());
    let (mut known, mut moments) = (BTreeMap::new(), Vec::new());
    for picture in pictures(&folder.join("stills")) {
        let name = picture
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        fs::create_dir_all(out.join(&name))?;
        let started = Instant::now();
        known.insert(name.clone(), finder.prepare(&picture, &out.join(&name))?);
        eprintln!("{name}: {} ms", started.elapsed().as_millis());
    }
    fs::create_dir_all(out.join("moments-night"))?;
    for moment in pictures(&folder.join("moments")) {
        let copy = out
            .join("moments-night")
            .join(moment.file_name().unwrap_or_default());
        moments.push(finder.prepare_moment(&moment, &copy)?);
    }
    fs::write(
        out.join("pictures.json"),
        serde_json::to_vec_pretty(&known)?,
    )?;
    fs::write(out.join("strip.json"), serde_json::to_vec_pretty(&moments)?)?;
    Ok(())
}
