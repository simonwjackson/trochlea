//! An index that GStreamer can use, made from the one that YouTube sends. Pure.
//!
//! YouTube's MP4 has its index in front, in the box `sidx`. GStreamer's `qtdemux` reads that box only for the length, and
//! looks for an index at the end of the file, in the box `mfra`. Without one, a jump walks through every part between
//! here and there: 207 MB for eight minutes. So the reader shows a `mfra` behind the last byte.

fn number(bytes: &[u8], at: usize, length: usize) -> Option<u64> {
    let bytes = bytes.get(at..at.checked_add(length)?)?;
    Some(
        bytes
            .iter()
            .fold(0, |number, byte| (number << 8) | u64::from(*byte)),
    )
}

fn place(bytes: &[u8], at: usize, length: usize) -> Option<usize> {
    usize::try_from(number(bytes, at, length)?).ok()
}

/// The content of the first box with this name, at any depth: a search for its name is enough in a header.
fn content<'a>(bytes: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let at = bytes.windows(4).position(|window| window == name)?;
    bytes.get(at + 4..)
}

/// The track number in `tkhd` and the time scale in `mdhd` stand at the same place.
fn field(bytes: &[u8], name: &[u8; 4]) -> Option<u64> {
    let content = content(bytes, name)?;
    let wide = content.first()? == &1;
    number(content, if wide { 20 } else { 12 }, 4)
}

fn boxed(name: &[u8; 4], content: &[u8]) -> Option<Vec<u8>> {
    let size = u32::try_from(content.len() + 8).ok()?;
    Some([&size.to_be_bytes()[..], name, content].concat())
}

/// Where the box `sidx` lies in the front of an MP4 file: its place and its size. `None` for every other file, and when
/// the file is not cut into parts.
fn find_sidx(head: &[u8]) -> Option<(usize, usize)> {
    if head.get(4..8)? != b"ftyp" {
        return None;
    }
    let mut at = 0;
    loop {
        let (size, name) = (place(head, at, 4)?, head.get(at + 4..at + 8)?);
        match name {
            b"sidx" => return Some((at, size)),
            b"moof" | b"mdat" => return None,
            _ if size < 8 => return None,
            _ => at = at.checked_add(size)?,
        }
    }
}

/// The box `mfra` for a file that begins with these bytes. `None` when it needs none: WebM has an index that GStreamer
/// finds by itself.
pub(super) fn tail(head: &[u8]) -> Option<Vec<u8>> {
    let (from, size) = find_sidx(head)?;
    let (header, sidx) = (head.get(..from)?, head.get(from..from.checked_add(size)?)?);
    let (track, scale) = (field(header, b"tkhd")?, field(header, b"mdhd")?);
    let wide = if *sidx.get(8)? == 0 { 4 } else { 8 };
    let own_scale = number(sidx, 16, 4).filter(|scale| *scale > 0)?;
    let mut time = number(sidx, 20, wide)?;
    let after = u64::try_from(from.checked_add(size)?).ok()?;
    let mut part = after.checked_add(number(sidx, 20 + wide, wide)?)?;
    let list = 20 + 2 * wide + 4;
    let count = number(sidx, list - 2, 2)?;
    let mut entries = Vec::new();
    for value in [0x0100_0000, track, 0, count] {
        entries.extend(u32::try_from(value).ok()?.to_be_bytes());
    }
    for n in 0..usize::try_from(count).ok()? {
        let entry = list + 12 * n;
        let in_track = u128::from(time) * u128::from(scale) / u128::from(own_scale);
        entries.extend(u64::try_from(in_track).ok()?.to_be_bytes());
        entries.extend(part.to_be_bytes());
        entries.extend([1, 1, 1]);
        // The upper bit says that the entry leads to another index. YouTube has none of those.
        part = part.checked_add(number(sidx, entry, 4)? & 0x7fff_ffff)?;
        time = time.checked_add(number(sidx, entry + 4, 4)?)?;
    }
    let entries = boxed(b"tfra", &entries)?;
    let whole = u32::try_from(entries.len() + 8 + 16).ok()?;
    let end = boxed(b"mfro", &[[0; 4], whole.to_be_bytes()].concat())?;
    boxed(b"mfra", &[entries, end].concat())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn words(list: &[u32]) -> Vec<u8> {
        list.iter().flat_map(|word| word.to_be_bytes()).collect()
    }

    fn file(sidx: &[u32]) -> Vec<u8> {
        let track = boxed(b"tkhd", &words(&[0, 0, 0, 7])).unwrap();
        let scale = boxed(b"mdhd", &words(&[0, 0, 0, 1000])).unwrap();
        [
            boxed(b"ftyp", b"dash").unwrap(),
            boxed(b"moov", &[track, scale].concat()).unwrap(),
            boxed(b"sidx", &words(sidx)).unwrap(),
        ]
        .concat()
    }

    #[test]
    fn an_index_at_the_front_becomes_one_at_the_end() {
        // A scale of 500, and two parts of four seconds with 100 and 200 bytes.
        let head = file(&[
            0,
            7,
            500,
            0,
            0,
            2,
            100,
            2000,
            0x9000_0000,
            200,
            2000,
            0x9000_0000,
        ]);
        let (begin, tail) = (head.len() as u64, tail(&head).unwrap());
        let at = |place, length| number(&tail, place, length).unwrap();
        assert_eq!(
            at(tail.len() - 4, 4),
            tail.len() as u64,
            "mfro names the size of mfra"
        );
        assert_eq!((at(0, 4), at(20, 4)), (tail.len() as u64, 7));
        let entry = |n: usize| (at(32 + 19 * n, 8), at(40 + 19 * n, 8));
        assert_eq!(entry(0), (0, begin));
        assert_eq!(
            entry(1),
            (4000, begin + 100),
            "in the time scale of the track"
        );
    }

    #[test]
    fn other_files_have_none() {
        assert_eq!(tail(b"\x1a\x45\xdf\xa3 this is WebM"), None);
        assert_eq!(tail(&boxed(b"ftyp", b"dash").unwrap()), None);
        assert_eq!(tail(b""), None);
    }

    #[test]
    fn a_damaged_index_is_none_and_no_crash() {
        let whole = file(&[0, 7, 500, 0, 0, 2, 100, 2000, 0, 200, 2000, 0]);
        for length in 0..whole.len() {
            assert_eq!(tail(&whole[..length]), None, "{length}");
        }
        // Every byte once with every bit turned: whatever comes out, it comes out.
        for place in 0..whole.len() {
            let mut damaged = whole.clone();
            damaged[place] ^= 0xff;
            let _ = tail(&damaged);
        }
    }
}
