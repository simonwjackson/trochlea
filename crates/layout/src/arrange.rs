//! The words right under or over their own picture, on its side of the cut. Nothing of them ever stands across the cut.
//!
//! There are three ways to stand. The lowest one that keeps the title large is taken; where there is height to spare, the one
//! with the largest title.

use crate::{
    letters::Font,
    scale::{Scale, room},
    words::{Acts, Focus, How, Said, Text},
};

/// What stands between Play and the quieter words beside it.
const APART: f64 = 24.0;
pub(crate) const APART_IN_A_STACK: f64 = 16.0;

/// How the words stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Title, Play and "Not for me" beside each other, in a wide window.
    Row,
    /// The title, and beside it Play over "Not for me".
    Beside,
    /// The title over Play. `true`: "Not for me" fits beside Play.
    Stack(bool),
}

/// The words in some width, from their own corner.
#[derive(Clone, Debug)]
pub(crate) struct Block {
    kind: Kind,
    text: Text,
    pub width: f64,
    pub height: f64,
}

impl Said {
    /// How the words stand in a width. `spare` is the height that is there anyway.
    pub fn arrange(&self, scale: &Scale, width: f64, spare: f64) -> Block {
        let act = &self.actions;
        let how = How {
            least: 90.0,
            sizes: 4,
            font: Font::Text,
            smaller: 75.0,
            between: scale.words.between,
        };
        let gap = 1.9 * room(scale.fact.size) + 4.0;
        let (row, column) = (act.row(APART), act.column());
        let mut best: Option<Block> = None;
        let mut offer = |kind: Kind, text: Text, width: f64, height: f64| {
            let price = |height: f64, text: &Text| height.max(spare) + text.price;
            let better = |best: &Block| price(height, &text) < price(best.height, &best.text) - 0.5;
            if best.as_ref().is_none_or(better) {
                best = Some(Block {
                    kind,
                    text,
                    width,
                    height,
                });
            }
        };
        if scale.beside {
            for text in self.texts(scale, how, width - gap - row) {
                let (width, height) = (text.width + gap + row, text.height.max(act.high));
                offer(Kind::Row, text, width, height);
            }
        }
        if act.refuse.is_some() {
            for text in self.texts(scale, how, width - gap - column) {
                let (width, height) = (text.width + gap + column, text.height.max(act.tall));
                offer(Kind::Beside, text, width, height);
            }
        }
        let both = act.row(APART_IN_A_STACK);
        let fits = act.refuse.is_none() || both <= width;
        let (wide, high) = if fits {
            (both, act.high)
        } else {
            (column, act.tall)
        };
        for text in self.texts(scale, how, width) {
            let (width, height) = (text.width.max(wide), text.height + scale.words.act + high);
            offer(Kind::Stack(fits), text, width, height);
        }
        best.unwrap_or_else(|| {
            let text = self.cut_short(scale, how, width);
            Block {
                kind: Kind::Stack(false),
                width: text.width,
                height: text.height + scale.words.act + act.tall,
                text,
            }
        })
    }

    /// The same words somewhere on the page. `end`: where the actions may end when they stand at the far end of it, as on a
    /// phone under the first video.
    pub fn place(
        &self,
        block: &Block,
        scale: &Scale,
        (x, y): (f64, f64),
        end: Option<f64>,
    ) -> Focus {
        let (act, text) = (&self.actions, &block.text);
        let stack = matches!(block.kind, Kind::Stack(_));
        let end = end.filter(|_| !stack);
        let plate_x = match (block.kind, end) {
            (Kind::Stack(_), _) => x,
            (Kind::Row, Some(end)) => end - (act.width + APART + act.refuse_width()),
            (_, Some(end)) => end - act.width,
            (Kind::Row, None) => x + block.width - act.row(APART),
            (_, None) => x + block.width - act.column(),
        };
        let plate_y = match block.kind {
            Kind::Stack(_) => y + text.height + scale.words.act,
            Kind::Row => y + block.height / 2.0 - act.high / 2.0,
            Kind::Beside => y + (block.height - act.tall) / 2.0,
        };
        let plate_y = (plate_y + 0.5).floor();
        let refuse = match block.kind {
            Kind::Row => (plate_x + act.width + APART, plate_y + act.high / 2.0),
            Kind::Stack(true) => (
                plate_x + act.width + APART_IN_A_STACK,
                plate_y + act.high / 2.0,
            ),
            _ => (
                end.map_or(plate_x, |end| end - act.refuse_width()),
                act.under(plate_y + act.high),
            ),
        };
        let acts = Acts {
            plate: (plate_x, plate_y),
            leans_left: end.is_some(),
            refuse,
        };
        let title_y = y + if stack {
            0.0
        } else {
            (block.height - text.height) / 2.0
        };
        self.focus(text, scale, (x, title_y), act, acts)
    }
}
