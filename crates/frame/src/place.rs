//! Where a frame goes in the window. Pure.

/// A part of the window in its pixels, from the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// How the picture lies in the window. A phone whose window stays upright still gets a wide picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    Upright,
    /// A quarter turn clockwise.
    Right,
    /// A quarter turn against the clock.
    Left,
}

/// Four corners for a strip of two triangles: top left, top right, bottom left, bottom right. Each has its place in
/// the window (-1 to 1, up is more) and its place in the picture (0 to 1, down is more).
///
/// The picture is as large as it can be in the area, in its own shape, and in the middle.
#[allow(clippy::cast_precision_loss)] // No window has millions of pixels in a row.
pub(crate) fn corners(
    picture: (u32, u32),
    window: (u32, u32),
    area: Area,
    turn: Turn,
) -> [f32; 16] {
    let (w, h) = (window.0.max(1) as f32, window.1.max(1) as f32);
    let (pw, ph) = (picture.0.max(1) as f32, picture.1.max(1) as f32);
    let (pw, ph) = match turn {
        Turn::Upright => (pw, ph),
        Turn::Right | Turn::Left => (ph, pw),
    };
    let scale = (area.width / pw).min(area.height / ph);
    let (pw, ph) = (pw * scale, ph * scale);
    let (x, y) = (
        area.x + (area.width - pw) / 2.0,
        area.y + (area.height - ph) / 2.0,
    );
    let (left, right) = (x / w * 2.0 - 1.0, (x + pw) / w * 2.0 - 1.0);
    let (top, bottom) = (1.0 - y / h * 2.0, 1.0 - (y + ph) / h * 2.0);
    let places = [[left, top], [right, top], [left, bottom], [right, bottom]];
    let of_picture = match turn {
        Turn::Upright => [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
        Turn::Right => [[0.0, 1.0], [0.0, 0.0], [1.0, 1.0], [1.0, 0.0]],
        Turn::Left => [[1.0, 0.0], [1.0, 1.0], [0.0, 0.0], [0.0, 1.0]],
    };
    let mut all = [0.0; 16];
    for (n, (place, picture)) in places.iter().zip(of_picture).enumerate() {
        all[n * 4..n * 4 + 2].copy_from_slice(place);
        all[n * 4 + 2..n * 4 + 4].copy_from_slice(&picture);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 2000.0,
        height: 1000.0,
    };

    fn place(corners: &[f32; 16], n: usize) -> [f32; 2] {
        [corners[n * 4], corners[n * 4 + 1]]
    }

    fn picture(corners: &[f32; 16], n: usize) -> [f32; 2] {
        [corners[n * 4 + 2], corners[n * 4 + 3]]
    }

    #[test]
    fn a_picture_keeps_its_shape_in_the_middle() {
        let all = corners((500, 500), (2000, 1000), FULL, Turn::Upright);
        assert_eq!(
            (place(&all, 0), place(&all, 3)),
            ([-0.5, 1.0], [0.5, -1.0]),
            "a square in a wide window has bars at its sides"
        );
        assert_eq!((picture(&all, 0), picture(&all, 3)), ([0.0; 2], [1.0; 2]));
    }

    #[test]
    fn an_area_moves_the_picture() {
        let half = Area {
            x: 1000.0,
            y: 500.0,
            width: 1000.0,
            height: 500.0,
        };
        let all = corners((200, 100), (2000, 1000), half, Turn::Upright);
        assert_eq!((place(&all, 0), place(&all, 3)), ([0.0, 0.0], [1.0, -1.0]));
    }

    #[test]
    fn turned_to_the_right_the_foot_of_the_picture_is_at_the_left() {
        let upright = Area {
            width: 1000.0,
            height: 2000.0,
            ..FULL
        };
        let all = corners((200, 100), (1000, 2000), upright, Turn::Right);
        assert_eq!((place(&all, 0), place(&all, 3)), ([-1.0, 1.0], [1.0, -1.0]));
        assert_eq!(picture(&all, 0), [0.0, 1.0], "top left: the lower left");
        assert_eq!(picture(&all, 1), [0.0, 0.0], "top right: the upper left");
        let all = corners((200, 100), (1000, 2000), upright, Turn::Left);
        assert_eq!(picture(&all, 0), [1.0, 0.0], "top left: the upper right");
    }
}
