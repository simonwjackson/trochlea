//! The window: it takes presses and messages, and draws what stands there now.

use std::{
    cell::RefCell,
    collections::VecDeque,
    fmt,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use jiff::ZonedDateTime;
use slint::{ComponentHandle, Global, PlatformError, Timer, TimerMode};

use crate::{
    layout::{self, CUT, Scale, Window},
    list::{Content, Listed, Name, list},
    messages::{Around, Ask, Tell},
    pages::{Act, Notice, Pages, Place, Shown, View},
    paint::Shelf,
    pieces::Rect,
    say::{Saying, say},
    show::{self, Acts, ListShow, Slot, px},
    ui,
};

/// What the screens need from outside.
pub struct Setup {
    pub now: Box<dyn Fn() -> ZonedDateTime>,
    /// Hears everything that he asks for. It must not wait: the window stands still while it does.
    pub ask: Box<dyn Fn(Ask)>,
}

impl fmt::Debug for Setup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Setup")
    }
}

/// The window with everything in it.
pub struct Screens {
    desk: Rc<RefCell<Desk>>,
    app: ui::App,
    queue: Queue,
}

impl fmt::Debug for Screens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Screens")
            .field("desk", &self.desk)
            .finish_non_exhaustive()
    }
}

type Queue = Arc<Mutex<VecDeque<Tell>>>;

/// Tells the screens something, from any thread.
#[derive(Clone)]
pub struct Teller {
    queue: Queue,
    app: slint::Weak<ui::App>,
}

impl fmt::Debug for Teller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Teller")
    }
}

impl Teller {
    /// In the order in which it is called. After the window is closed it does nothing.
    pub fn tell(&self, tell: Tell) {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(tell);
        // An error means that the window is gone.
        let _ = self.app.upgrade_in_event_loop(|app| app.invoke_told());
    }
}

/// One of the pictures in the light: whose it is, and where.
#[derive(Clone, Debug, PartialEq)]
struct Stands {
    place: Place,
    video: usize,
    panel: Rect,
}

struct Desk {
    setup: Setup,
    app: slint::Weak<ui::App>,
    pages: Pages,
    acts: Acts<Act>,
    list: ListShow,
    slot: Slot,
    stands: Option<Stands>,
    shelf: Shelf,
    /// What stood here at the last drawing.
    drawn: Option<Drawn>,
    /// How far he rolled each page.
    rolled: Vec<(Place, f64)>,
    timer: Timer,
}

#[derive(Debug)]
struct Drawn {
    place: Place,
    rows: Rows,
}

/// The titles of a list and where they stood, to know what moved.
#[derive(Debug, Default)]
struct Rows {
    all: Vec<(String, f64)>,
    lit: Option<usize>,
}

impl fmt::Debug for Desk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Desk")
            .field("drawn", &self.drawn)
            .finish_non_exhaustive()
    }
}

impl Screens {
    /// Makes the window. It appears with [`Screens::run`].
    ///
    /// # Errors
    /// When there is no display, or it has no OpenGL.
    pub fn new(setup: Setup) -> Result<Self, PlatformError> {
        let app = ui::App::new()?;
        ui::Look::get(&app).set_lean(px(CUT));
        let desk = Rc::new(RefCell::new(Desk {
            setup,
            app: app.as_weak(),
            pages: Pages::default(),
            acts: Acts::new(),
            list: ListShow::new(),
            slot: Slot::default(),
            stands: None,
            shelf: Shelf::default(),
            drawn: None,
            rolled: Vec::new(),
            timer: Timer::default(),
        }));
        app.set_rows(desk.borrow().list.rows.clone().into());
        let queue = Queue::default();
        listen(&app, &desk, &queue);
        Desk::draw(&desk);
        Ok(Self { desk, app, queue })
    }

    #[must_use]
    pub fn teller(&self) -> Teller {
        Teller {
            queue: self.queue.clone(),
            app: self.app.as_weak(),
        }
    }

    /// Tells the screens something at once. Only the thread of the window can do that.
    pub fn tell(&self, tell: Tell) {
        Desk::tell(&self.desk, tell);
    }

    /// Shows the window until he closes it.
    ///
    /// # Errors
    /// When the window cannot be shown.
    pub fn run(&self) -> Result<(), PlatformError> {
        self.app.run()
    }

    /// What a press does, for a test that is about the page and not about the press.
    #[doc(hidden)]
    pub fn act(&self, act: Act) {
        Desk::press(&self.desk, act);
    }

    #[doc(hidden)]
    pub fn light(&self, row: usize) {
        Desk::light(&self.desk, row);
    }

    /// He wrote this into the line of the page, and pressed Enter.
    #[doc(hidden)]
    pub fn typed(&self, words: &str) {
        self.app.set_typed(words.into());
        self.app.invoke_edited(words.into());
        self.app.invoke_entered();
    }

    /// How far the list is rolled.
    #[doc(hidden)]
    #[must_use]
    pub fn rolled(&self) -> f64 {
        f64::from(self.app.get_rolled())
    }

    /// Forgets everything, as if the app was started just now.
    #[doc(hidden)]
    pub fn begin_again(&self) {
        let mut desk = self.desk.borrow_mut();
        desk.pages = Pages::default();
        desk.drawn = None;
        desk.stands = None;
        desk.rolled.clear();
        drop(desk);
        self.app.invoke_roll_to(0.0, true);
        Desk::draw(&self.desk);
    }

    #[must_use]
    pub fn window(&self) -> &slint::Window {
        self.app.window()
    }

    /// Shows the window, for a program that has a loop of its own.
    ///
    /// # Errors
    /// When the window cannot be shown.
    pub fn show(&self) -> Result<(), PlatformError> {
        self.app.show()
    }
}

fn listen(app: &ui::App, desk: &Rc<RefCell<Desk>>, queue: &Queue) {
    let with = |act: fn(&Rc<RefCell<Desk>>)| {
        let desk = Rc::downgrade(desk);
        move || {
            if let Some(desk) = desk.upgrade() {
                act(&desk);
            }
        }
    };
    app.on_back(with(|desk| Desk::press(desk, Act::Back)));
    app.on_entered(with(|desk| {
        let ask = desk.borrow_mut().pages.enter();
        Desk::after(desk, ask);
        if let Some(app) = desk.borrow().app.upgrade() {
            app.invoke_listen();
        }
    }));
    app.on_play(with(|desk| {
        let act = desk.borrow().plays();
        if let Some(act) = act {
            Desk::press(desk, act);
        }
    }));
    app.on_resized(with(Desk::draw));
    let weak = Rc::downgrade(desk);
    app.on_swiped_at(move |y| {
        let Some(desk) = weak.upgrade() else { return };
        let row = desk.borrow().row_at(f64::from(y));
        let ask = row.and_then(|row| desk.borrow_mut().pages.swipe(row));
        Desk::after(&desk, ask);
    });
    app.on_swiped_lit(with(|desk| {
        let row = desk.borrow().lit();
        let ask = row.and_then(|row| desk.borrow_mut().pages.swipe(row));
        Desk::after(desk, ask);
    }));
    let weak = Rc::downgrade(desk);
    app.on_pressed(move |number| {
        let Some(desk) = weak.upgrade() else { return };
        let act = desk.borrow().acts.get(number);
        if let Some(act) = act {
            Desk::press(&desk, act);
        }
    });
    let weak = Rc::downgrade(desk);
    app.on_go(move |here| {
        let place = match here {
            ui::Here::Search => Place::Search,
            ui::Here::Fresh => Place::New,
            ui::Here::History => Place::History,
            ui::Here::Settings => Place::Settings,
            ui::Here::None => return,
        };
        if let Some(desk) = weak.upgrade() {
            Desk::press(&desk, Act::Go(place));
        }
    });
    let weak = Rc::downgrade(desk);
    app.on_light(move |row| {
        if let (Some(desk), Ok(row)) = (weak.upgrade(), usize::try_from(row)) {
            Desk::light(&desk, row);
        }
    });
    let weak = Rc::downgrade(desk);
    app.on_swiped(move |row| {
        if let (Some(desk), Ok(row)) = (weak.upgrade(), usize::try_from(row)) {
            let ask = desk.borrow_mut().pages.swipe(row);
            Desk::after(&desk, ask);
        }
    });
    let weak = Rc::downgrade(desk);
    app.on_step(move |by| {
        let Some(desk) = weak.upgrade() else { return };
        let row = desk
            .borrow()
            .lit()
            .and_then(|lit| lit.checked_add_signed(by as isize));
        if let Some(row) = row {
            Desk::light(&desk, row);
        }
    });
    let weak = Rc::downgrade(desk);
    app.on_edited(move |text| {
        let Some(desk) = weak.upgrade() else { return };
        desk.borrow_mut().pages.typed(&text);
        // What he types stands there already. Only a list that he narrows looks different.
        if desk
            .borrow()
            .drawn
            .as_ref()
            .is_some_and(|drawn| drawn.place == Place::Followed)
        {
            Desk::draw(&desk);
        }
    });
    let (weak, queue) = (Rc::downgrade(desk), queue.clone());
    app.on_told(move || {
        let Some(desk) = weak.upgrade() else { return };
        let next = || {
            queue
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front()
        };
        while let Some(tell) = next() {
            Desk::tell(&desk, tell);
        }
    });
}

impl Desk {
    fn tell(desk: &Rc<RefCell<Self>>, tell: Tell) {
        let ask = {
            let mut desk = desk.borrow_mut();
            let now = (desk.setup.now)();
            desk.pages.tell(tell, &now)
        };
        Self::after(desk, ask);
    }

    fn press(desk: &Rc<RefCell<Self>>, act: Act) {
        let ask = {
            let mut desk = desk.borrow_mut();
            let now = (desk.setup.now)();
            desk.pages.press(act, &now)
        };
        Self::after(desk, ask);
    }

    fn light(desk: &Rc<RefCell<Self>>, row: usize) {
        let ask = desk.borrow_mut().pages.light(row);
        Self::after(desk, ask);
    }

    /// Draws first, so that he sees at once that something happened, and then asks.
    fn after(desk: &Rc<RefCell<Self>>, ask: Option<Ask>) {
        Self::draw(desk);
        if let Some(ask) = ask {
            (desk.borrow().setup.ask)(ask);
        }
        Self::wait(desk);
    }

    /// Comes back when the time to undo something is over.
    fn wait(desk: &Rc<RefCell<Self>>) {
        let this = desk.borrow();
        let Some(next) = this.pages.next_tick() else {
            this.timer.stop();
            return;
        };
        let left = next.duration_since((this.setup.now)().timestamp());
        let left = Duration::try_from(left).unwrap_or_default();
        let weak = Rc::downgrade(desk);
        this.timer.start(TimerMode::SingleShot, left, move || {
            let Some(desk) = weak.upgrade() else { return };
            let changed = {
                let mut desk = desk.borrow_mut();
                let now = (desk.setup.now)().timestamp();
                desk.pages.tick(now)
            };
            if changed {
                Self::draw(&desk);
            }
            Self::wait(&desk);
        });
    }

    fn lit(&self) -> Option<usize> {
        match self.pages.shown(&(self.setup.now)()).view {
            View::List { lit, .. } => lit,
            _ => None,
        }
    }

    /// The row at this height of the list, with the picture that it opened.
    fn row_at(&self, y: f64) -> Option<usize> {
        let shown = self.pages.shown(&(self.setup.now)());
        let View::List { content, lit } = shown.view else {
            return None;
        };
        let app = self.app.upgrade()?;
        let (window, _) = window(&app, &self.pages.around, shown.notice.is_some());
        let listed = list(&content, &window, lit);
        let y = y + listed.top;
        // A row begins in the middle between its letters and those before it.
        let reach = listed.gap / 2.0;
        let row = listed.rows.iter().rposition(|row| row.y - reach <= y)?;
        (y < listed.length).then_some(row)
    }

    /// What Enter does: it plays the video in the light.
    fn plays(&self) -> Option<Act> {
        match self.pages.shown(&(self.setup.now)()).view {
            View::List { content, lit } => {
                content.items.get(lit?).map(|item| item.play.act.clone())
            }
            _ => None,
        }
    }

    fn draw(desk: &Rc<RefCell<Self>>) {
        let mut this = desk.borrow_mut();
        let Some(app) = this.app.upgrade() else {
            return;
        };
        let now = (this.setup.now)();
        let shown = this.pages.shown(&now);
        let around = this.pages.around;
        let (window, pixels) = window(&app, &around, shown.notice.is_some());
        ui::Look::get(&app).set_still(around.still);
        this.acts = Acts::new();
        this.remember(&app, &shown);
        let scale = Scale::of(&window);
        match &shown.view {
            View::Saying(saying) => this.words(&app, saying, &window),
            View::List { content, lit } => {
                this.videos(&app, &shown, content, *lit, &window, pixels)
            }
            View::Today => app.set_showing(ui::Showing::Nothing),
        }
        this.around(&app, &shown, &scale);
        let place = shown.place;
        let new = this.drawn.as_ref().is_none_or(|drawn| drawn.place != place);
        if let Some(drawn) = &mut this.drawn {
            drawn.place = place.clone();
        } else {
            this.drawn = Some(Drawn {
                place: place.clone(),
                rows: Rows::default(),
            });
        }
        drop(this);
        if new && place == Place::Search && app.get_typed().is_empty() {
            app.invoke_type();
        } else if new {
            app.invoke_listen();
        }
    }

    /// Keeps how far he rolled the page that he leaves, and finds it again when he comes back.
    fn remember(&mut self, app: &ui::App, shown: &Shown) {
        let Some(drawn) = &self.drawn else { return };
        if drawn.place == shown.place {
            return;
        }
        let left = (drawn.place.clone(), f64::from(app.get_rolled()));
        self.rolled.retain(|(place, _)| *place != left.0);
        self.rolled.push(left);
        // The light is where he left it, so the page is too.
        let before = self.rolled.iter().find(|(place, _)| *place == shown.place);
        app.invoke_roll_to(px(before.map_or(0.0, |(_, rolled)| *rolled)), true);
        self.stands = None;
        if let Some(drawn) = &mut self.drawn {
            drawn.rows = Rows::default();
        }
    }

    fn words(&mut self, app: &ui::App, saying: &Saying<Act>, window: &Window) {
        let said = say(saying, window);
        app.set_say(show::say(saying, &said, &mut self.acts));
        app.set_showing(ui::Showing::Words);
    }

    fn videos(
        &mut self,
        app: &ui::App,
        shown: &Shown,
        content: &Content<Act>,
        lit: Option<usize>,
        window: &Window,
        pixels: f64,
    ) {
        let listed = list(content, window, lit);
        self.picture(app, shown, &listed, pixels);
        app.set_list(show::list(
            &listed,
            shown.place == Place::New,
            &mut self.acts,
        ));
        self.list.show_rows(content, &listed);
        if let Name::Field { typed, .. } = &content.head.name
            && app.get_typed() != typed.as_str()
        {
            app.set_typed(typed.into());
            app.invoke_to_the_end();
        }
        app.set_showing(ui::Showing::List);
        self.roll(app, content, &listed);
    }

    /// The row in the light stays under the finger, while the rows above it close. When the light went to another row, all
    /// that it shows comes into sight. Otherwise the list stays where he rolled it.
    fn roll(&mut self, app: &ui::App, content: &Content<Act>, listed: &Listed<Act>) {
        // From the end of the head: one small line above it, or an open filter, moves all rows and none of them against the
        // others.
        let rows = listed.rows.iter().map(|row| row.y - listed.head.bottom);
        let titles = content.items.iter().map(|item| item.title.clone());
        let lit = listed.lit;
        let now = Rows {
            all: titles.zip(rows).collect(),
            lit,
        };
        let before = self
            .drawn
            .as_mut()
            .map(|drawn| std::mem::replace(&mut drawn.rows, now));
        let (Some(before), Some(lit)) = (before, lit) else {
            return;
        };
        let row = &listed.rows[lit];
        let title = &content.items[lit].title;
        let Some((_, old)) = before.all.iter().find(|(before, _)| before == title) else {
            return;
        };
        let moved = before
            .lit
            .and_then(|lit| before.all.get(lit))
            .is_none_or(|(before, _)| before != title);
        let rolled = f64::from(app.get_rolled());
        let mut to = rolled + row.y - listed.head.bottom - old;
        if moved {
            let seen = listed.bottom - listed.top;
            let end = match &listed.shot {
                Some(shot) if !listed.beside => {
                    let plate = shot.plate.rect.y + shot.plate.rect.height;
                    let words = shot
                        .presses
                        .iter()
                        .map(|press| press.hit().y + press.hit().height);
                    words.fold(plate, f64::max)
                }
                _ => row.y + row.height + listed.gap,
            };
            let start = row.y - listed.head.bottom - listed.gap / 2.0;
            to = to
                .max(end - listed.top - seen + layout::room(listed.size))
                .min(start.max(0.0));
        }
        let to = to.clamp(0.0, (listed.length - listed.bottom).max(0.0));
        if (to - rolled).abs() > 0.5 {
            app.invoke_roll_to(px(to), false);
        }
    }

    /// The picture of the video in the light comes, and the one before it goes out.
    fn picture(&mut self, app: &ui::App, shown: &Shown, listed: &Listed<Act>, pixels: f64) {
        let Some((shot, video)) = listed.shot.as_ref().zip(listed.lit) else {
            app.set_shot_a(ui::ShotView::default());
            app.set_shot_b(ui::ShotView::default());
            self.stands = None;
            return;
        };
        let stands = Stands {
            place: shown.place.clone(),
            video,
            panel: shot.panel,
        };
        let same = self
            .stands
            .as_ref()
            .is_none_or(|before| before.place == stands.place && before.video == stands.video);
        if !same {
            self.slot = self.slot.other();
        }
        self.stands = Some(stands);
        let picture = self.pages.lit_picture();
        let view = show::shot(
            shot,
            listed,
            picture.as_ref(),
            &mut self.shelf,
            pixels,
            &mut self.acts,
        );
        match self.slot {
            Slot::A => app.set_shot_a(view),
            Slot::B => app.set_shot_b(view),
        }
        app.set_a_on(self.slot == Slot::A);
    }

    fn around(&mut self, app: &ui::App, shown: &Shown, scale: &Scale) {
        let clock = self.pages.around.top > 0.0;
        let notice: Option<&Notice> = shown.notice.as_ref();
        app.set_notice(show::notice(
            notice,
            scale,
            clock,
            &mut self.acts,
            Clone::clone,
        ));
        app.set_frame(ui::FrameView {
            bare: shown.bare,
            back: shown.back,
            here: match shown.place {
                Place::Search => ui::Here::Search,
                Place::New => ui::Here::Fresh,
                Place::History => ui::Here::History,
                Place::Settings | Place::Followed | Place::Refused | Place::Import => {
                    ui::Here::Settings
                }
                _ => ui::Here::None,
            },
            pad: px(scale.pad),
            icon: px(scale.icon),
            top: px(scale.height - scale.bottom - scale.foot),
            height: px(scale.foot + scale.bottom),
        });
    }
}

/// The window in px, and how many pixels of the screen one px has.
fn window(app: &ui::App, around: &Around, notice: bool) -> (Window, f64) {
    let pixels = f64::from(app.window().scale_factor());
    let size = app.window().size();
    let window = Window {
        width: f64::from(size.width) / pixels,
        height: f64::from(size.height) / pixels,
        large: around.large,
        top: around.top,
        bottom: around.bottom,
        notice,
    };
    (window, pixels)
}
