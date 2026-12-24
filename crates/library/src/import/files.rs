//! Opens what he chose: a zip, a folder, several zips in a folder, or one file.

use std::{
    ffi::OsStr,
    fs::{self, File},
    io::{self, BufReader, Read},
    path::Path,
};

/// A history of many years has some 100 MB. More than this is no history.
const LARGEST: u64 = 1 << 30;
/// `Takeout/YouTube and YouTube Music/history/` is three deep. This leaves room for a few more.
const DEEPEST: u32 = 8;

/// The files that can be part of an export, by the ending of their name. That one stays the same
/// in every language.
pub(super) enum Content {
    Csv(Vec<u8>),
    Json(Vec<u8>),
    Html(Vec<u8>),
    /// It had the right ending and could not be read.
    Unreadable,
}

/// Gives every file that can be part of an export, one after the other.
pub(super) fn each(path: &Path, take: &mut dyn FnMut(Content)) -> io::Result<()> {
    if fs::metadata(path)?.is_dir() {
        folder(path, 0, take)
    } else {
        // He pointed at this one, so an error that opens it is worth telling.
        one(path, take)
    }
}

fn folder(path: &Path, depth: u32, take: &mut dyn FnMut(Content)) -> io::Result<()> {
    let mut inside: Vec<_> = fs::read_dir(path)?.collect::<io::Result<_>>()?;
    inside.sort_by_key(fs::DirEntry::file_name);
    for entry in inside {
        let kind = entry.file_type()?;
        let path = entry.path();
        let hidden = entry.file_name().as_encoded_bytes().starts_with(b".");
        if kind.is_dir() && !hidden && depth < DEEPEST {
            // A folder without rights somewhere in there does not stop the rest.
            let _ = folder(&path, depth + 1, take);
        } else if kind.is_file() && one(&path, take).is_err() {
            take(Content::Unreadable);
        }
    }
    Ok(())
}

fn one(path: &Path, take: &mut dyn FnMut(Content)) -> io::Result<()> {
    let ending = path.extension().map(OsStr::to_ascii_lowercase);
    if ending.as_deref() == Some(OsStr::new("zip")) {
        return zip(path, take);
    }
    if let Some(kind) = kind(path) {
        take(whole(File::open(path)?, kind));
    }
    Ok(())
}

fn zip(path: &Path, take: &mut dyn FnMut(Content)) -> io::Result<()> {
    let file = BufReader::new(File::open(path)?);
    let Ok(mut zip) = zip::ZipArchive::new(file) else {
        take(Content::Unreadable);
        return Ok(());
    };
    for number in 0..zip.len() {
        // An export also holds his own videos. Only the list of names is read for those.
        let kind = match zip.name_for_index(number) {
            Some(Ok(name)) => kind(Path::new(&*name)),
            _ => None,
        };
        let Some(kind) = kind else { continue };
        match zip.by_index(number) {
            Ok(file) => take(whole(file, kind)),
            Err(_) => take(Content::Unreadable),
        }
    }
    Ok(())
}

type Kind = fn(Vec<u8>) -> Content;

fn kind(path: &Path) -> Option<Kind> {
    let ending = path.extension()?.to_ascii_lowercase();
    match ending.to_str()? {
        "csv" => Some(Content::Csv),
        "json" => Some(Content::Json),
        "html" | "htm" => Some(Content::Html),
        _ => None,
    }
}

fn whole(file: impl Read, kind: Kind) -> Content {
    let mut bytes = Vec::new();
    match file.take(LARGEST).read_to_end(&mut bytes) {
        Ok(_) => {
            if bytes.starts_with(b"\xef\xbb\xbf") {
                bytes.drain(..3);
            }
            kind(bytes)
        }
        Err(_) => Content::Unreadable,
    }
}
