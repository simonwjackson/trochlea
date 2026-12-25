//! Lays the pages out, apart from the window's thread: the best page takes up to a tenth of a second.

use std::sync::Arc;

use crate::{
    apart::Apart,
    layout::{Day, Page, Shape, Window},
};

/// How much time a page may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Care {
    /// The best page there is.
    Best,
    /// Nearly the best one, whose rows stay as they are when that is possible: while the window changes, and when he does
    /// something on the page. Nothing may jump under his finger then.
    Same,
}

/// The words and pictures of every page.
pub(super) type Shapes = Arc<Vec<Vec<Shape>>>;

#[derive(Debug)]
pub(super) struct Job {
    pub shapes: Shapes,
    pub window: Window,
    pub care: Care,
}

/// The pages of one window, one under the other.
#[derive(Clone, Debug)]
pub(super) struct Laid {
    pub shapes: Shapes,
    pub window: Window,
    /// Empty when the window is too small for any page.
    pub pages: Vec<Arc<Page>>,
}

pub(super) type Work = Apart<Job, Laid>;

pub(super) fn work(wake: impl Fn() + Send + 'static) -> Work {
    // What does not depend on the window is worked out once for each day, so the next window is faster.
    let mut known: Vec<(Vec<Shape>, Day)> = Vec::new();
    let mut last: Vec<Arc<Page>> = Vec::new();
    let lay = move |job: Job| {
        let Job {
            shapes,
            window,
            care,
        } = job;
        let mut days = Vec::with_capacity(shapes.len());
        for page in shapes.iter() {
            let at = known.iter().position(|(known, _)| known == page);
            days.push(at.map_or_else(
                || (page.clone(), Day::new(page.clone())),
                |at| known.swap_remove(at),
            ));
        }
        let page = |(i, (_, day)): (usize, &(Vec<Shape>, Day))| {
            let best = || day.page(&window);
            let page = match care {
                Care::Best => best(),
                Care::Same => day
                    .quick(&window, last.get(i).map(Arc::as_ref))
                    .or_else(best),
            };
            page.map(Arc::new)
        };
        let pages: Vec<_> = days.iter().enumerate().map_while(page).collect();
        known = days;
        last.clone_from(&pages);
        Laid {
            shapes,
            window,
            pages,
        }
    };
    Apart::new("layout", lay, wake)
}
