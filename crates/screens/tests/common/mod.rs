//! What the tests of the screens share.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

pub mod film;
pub mod guide;
pub mod ink;
pub mod invented;
pub mod paper;

use std::{cell::RefCell, rc::Rc};

use image::RgbaImage;
use jiff::{ZonedDateTime, civil, tz};
use trochlea_screens::{
    Screens, Setup,
    layout::Window,
    list::list,
    messages::{Around, Ask, Control, Tell},
    pages::{Act, Pages, View},
};

use paper::Hands;

/// Thursday, ten past seven in the morning. A fixed offset, because a clean system may have no time zone data.
pub fn now() -> ZonedDateTime {
    civil::date(2026, 12, 24)
        .at(7, 10, 0, 0)
        .to_zoned_datetime(tz::TimeZone::fixed(tz::offset(-7)))
        .unwrap()
}

/// The windows that every screen is drawn for, and what the system covers of them.
pub const SIZES: [(&str, f32, f32, f64, f64); 4] = [
    ("486x1075", 486.0, 1075.0, 30.0, 17.0),
    ("360x780", 360.0, 780.0, 30.0, 17.0),
    ("1280x800", 1280.0, 800.0, 0.0, 0.0),
    ("995x450", 995.0, 450.0, 0.0, 0.0),
];

/// So many pixels for each px, as in the pictures of the guide.
pub const PIXELS: f32 = 2.0;

/// The app without its other parts: what he asks for is written down, and the test answers.
pub struct Evening {
    pub hands: Hands,
    pub screens: Screens,
    pub asked: Rc<RefCell<Vec<Ask>>>,
    /// The same pages without a window, to know what stands there.
    pub pages: Pages,
    size: (f32, f32),
}

impl Evening {
    pub fn new() -> Self {
        let hands = Hands::new();
        let asked = Rc::new(RefCell::new(Vec::new()));
        let writes = asked.clone();
        let clock = hands.clock();
        let screens = Screens::new(Setup {
            now: Box::new(move || &now() + jiff::SignedDuration::try_from(clock.get()).unwrap()),
            ask: Box::new(move |ask| writes.borrow_mut().push(ask)),
        })
        .unwrap();
        screens.show().unwrap();
        Self {
            hands,
            screens,
            asked,
            pages: Pages::default(),
            size: (0.0, 0.0),
        }
    }

    pub fn size(&mut self, (_, width, height, top, bottom): (&str, f32, f32, f64, f64)) {
        self.size = (width, height);
        self.hands.resize(width, height, PIXELS);
        self.tell(Tell::Around(Around {
            top,
            bottom,
            ..Around::default()
        }));
        self.settled();
    }

    /// Until the page is laid out, and nothing moves any more.
    pub fn settled(&self) {
        self.screens.laid();
        self.hands.settle();
    }

    /// As if the app was started just now.
    pub fn begin(&mut self) {
        self.pages = Pages::default();
        self.screens.begin_again();
        self.asks();
    }

    /// He presses something. A test that is about the press itself uses `hands`.
    pub fn act(&mut self, act: Act) {
        self.pages.press(act.clone(), &now());
        self.screens.act(act);
        self.settled();
    }

    pub fn light(&mut self, row: usize) {
        self.pages.light(row);
        self.screens.light(row);
        self.settled();
    }

    /// He leaves the video that he just opened.
    pub fn leaves_the_video(&self) {
        self.hands.key(slint::platform::Key::Escape);
        self.settled();
        assert_eq!(self.asks(), [Ask::Control(Control::Stop)]);
    }

    /// The system asks for larger text.
    pub fn large(&mut self, large: f64) {
        let around = self.pages.around;
        self.tell(Tell::Around(Around { large, ..around }));
    }

    /// He writes this into the line of the page, and presses Enter.
    pub fn typed(&mut self, words: &str) {
        self.pages.typed(words);
        self.pages.enter();
        self.screens.typed(words);
        self.settled();
    }

    pub fn tell(&mut self, tell: Tell) {
        self.pages.tell(tell.clone(), &now());
        self.screens.tell(tell);
        self.settled();
    }

    /// The finished picture of the window. What is read apart from its thread is there.
    pub fn look(&self) -> RgbaImage {
        // A drawing says what is missing, and a few pictures come with each of the next ones.
        loop {
            let seen = self.hands.look();
            if !self.screens.rest() {
                return seen;
            }
        }
    }

    /// The window as the layout knows it.
    pub fn window(&self) -> Window {
        let around = self.pages.around;
        Window {
            large: around.large,
            top: around.top,
            bottom: around.bottom,
            notice: self.pages.shown(&now()).notice.is_some(),
            ..Window::new(f64::from(self.size.0), f64::from(self.size.1))
        }
    }

    /// The lines of words that do not stand where the layout put them.
    pub fn misplaced(&self) -> Vec<String> {
        let shown = self.pages.shown(&now());
        let rolled = self.screens.rolled();
        ink::misplaced(
            &self.look(),
            &shown,
            &self.window(),
            f64::from(PIXELS),
            rolled,
        )
    }

    /// The title in the light stands behind the head, or below the window.
    pub fn light_is_hidden(&self) -> Option<String> {
        let View::List { content, lit } = self.pages.shown(&now()).view else {
            return None;
        };
        let listed = list(&content, &self.window(), lit);
        let row = &listed.rows[listed.lit?];
        let y = row.y - self.screens.rolled();
        let hidden = y < listed.head.bottom - 1.0 || y + row.height > listed.bottom;
        hidden.then(|| {
            format!(
                "the light stands at {y:.0}, and the head ends at {:.0}",
                listed.head.bottom
            )
        })
    }

    /// The lines of words that have too little room.
    pub fn crowded(&self) -> Vec<String> {
        ink::crowded(&self.pages.shown(&now()), &self.window())
    }

    /// What he asked for since the last time.
    pub fn asks(&self) -> Vec<Ask> {
        self.asked.borrow_mut().drain(..).collect()
    }
}
