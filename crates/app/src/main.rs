//! ```text
//! trochlea [LINK]          opens the window
//! trochlea night           does the night's work without one, when it is due (D48)
//! trochlea night on|off    lets the timer of the package do that every night, or not any more
//! ```

use std::{
    env,
    error::Error,
    process::ExitCode,
    sync::{Arc, Once, OnceLock},
    time::Instant,
};

use jiff::{ZonedDateTime, tz::TimeZone};
use trochlea_app::{
    App, Folders, InFiles, Kit, Outer, Patience, World,
    bus::Bus,
    desktop::{Portals, listen_around},
    door::{self, Knock, Who},
    media::{Media, Press},
    night,
    timer::{self, Systemd},
};
use trochlea_frame::Frames;
use trochlea_screens::{
    Screens, Setup,
    messages::{Ask, Control, Outside, Tell},
};
use trochlea_stream::GitHub;
use trochlea_youtube::{Http, SystemClock};

fn main() -> ExitCode {
    let began = Instant::now();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_writer(std::io::stderr)
        .init();
    // The usual words of a panic can hold a title or an id. Where it happened is enough.
    std::panic::set_hook(Box::new(|broken| {
        let place = broken.location().map(ToString::to_string);
        tracing::error!(place, "a part of the app broke off");
    }));
    let mut words = env::args().skip(1);
    let (word, more) = (words.next(), words.next());
    let done = match word.as_deref() {
        Some("night") => match more.as_deref() {
            None => at_night(),
            Some("on") => wake_at_night(true),
            Some("off") => wake_at_night(false),
            Some(_) => Err("trochlea night [on|off]".into()),
        },
        Some("--version") => {
            println!("Trochlea {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => in_a_window(word, began),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("trochlea: {why}");
            ExitCode::FAILURE
        }
    }
}

fn world() -> Result<World, Box<dyn Error>> {
    let language = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| env::var(name).ok())
        .find(|name| !name.is_empty());
    Ok(World {
        folders: Folders::of_this_user()?,
        clock: Arc::new(SystemClock),
        zone: Arc::new(TimeZone::system),
        net: Arc::new(Http::new()),
        releases: Arc::new(GitHub::new()),
        power: Arc::new(InFiles::default()),
        desktop: Arc::new(Portals::default()),
        nightly: Arc::new(Systemd::default()),
        language: language.unwrap_or_default(),
        kit: Kit::from_environment()?,
        player: trochlea_player::Setup::default(),
        patience: Patience::default(),
    })
}

fn wake_at_night(on: bool) -> Result<(), Box<dyn Error>> {
    timer::decide(&Folders::of_this_user()?, &Systemd::default(), on)?;
    Ok(())
}

fn at_night() -> Result<(), Box<dyn Error>> {
    // Nothing is lost when the work stops anywhere, so it stops here: the window that opens must not wait.
    let done = night::alone(&world()?, || std::process::exit(0));
    tracing::info!(?done, "the night's work");
    Ok(())
}

/// The screen for watching is still being drawn. Until it is there, a video opens in the browser.
fn until_there_is_a_player(ask: Ask) -> Ask {
    match ask {
        Ask::Watch(video) => Ask::Open(Outside::Video(video.id)),
        other => other,
    }
}

fn in_a_window(link: Option<String>, began: Instant) -> Result<(), Box<dyn Error>> {
    let world = world()?;
    let knock = |link: Option<String>| {
        let front = Knock::Front {
            link,
            token: env::var("XDG_ACTIVATION_TOKEN").ok(),
        };
        door::knock(&world.folders, &front) == Some(Who::Window)
    };
    // The app runs already, and has the link now.
    if knock(link.clone()) {
        return Ok(());
    }
    let app: Arc<OnceLock<App>> = Arc::default();
    let ask = |app: &Arc<OnceLock<App>>| {
        let app = app.clone();
        move |ask: Ask| {
            if let Some(app) = app.get() {
                app.ask(ask);
            }
        }
    };
    let (outside, inside) = (ask(&app), ask(&app));
    let media = Arc::new(Media::new(Bus::His, move |press| {
        outside(Ask::Control(match press {
            Press::Play => Control::Play,
            // To leave the video is a matter of its page.
            Press::Pause | Press::Stop => Control::Pause,
            Press::Jump { to_ms } => Control::Jump { to_ms },
            Press::Front => return,
        }));
    }));
    let leaves = media.clone();
    // The first page draws its pictures itself, and needs OpenGL ES 3 for that. FemtoVG draws with whatever it gets.
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg".into())
        .require_opengl_es_with_version(3, 0)
        .select()?;
    let screens = Screens::new(Setup {
        now: Box::new(ZonedDateTime::now),
        ask: Box::new(move |ask| {
            if ask == Ask::Control(Control::Stop) {
                leaves.left();
            }
            inside(until_there_is_a_player(ask));
        }),
    })?;
    let (teller, others) = (screens.teller(), screens.teller());
    let another = Arc::new(OnceLock::new());
    let found = another.clone();
    let first = Once::new();
    let started = App::start(
        world.clone(),
        Frames::new(|| {}),
        move |tell| {
            if matches!(tell, Tell::Today(_)) {
                first.call_once(|| tracing::info!(after = ?began.elapsed(), "the first page"));
            }
            media.told(&tell);
            teller.tell(tell);
        },
        move |what| match what {
            Outer::Front { .. } => tracing::info!("he started the app again"),
            Outer::OtherWindow => {
                let _ = found.set(());
                let _ = slint::quit_event_loop();
            }
        },
    );
    // The desktop finds the icon by this name.
    if let Err(why) = slint::set_xdg_app_id("trochlea") {
        tracing::warn!(%why, "the window has no name");
    }
    if let Some(link) = link.clone() {
        started.open_link(link);
    }
    let _ = app.set(started);
    listen_around(move |around| others.tell(Tell::Around(around)));
    screens.run()?;
    if another.get().is_some() {
        knock(link);
    } else if let Some(app) = app.get() {
        app.close();
    }
    // Whatever still works beside the window, such as a night, goes on another time. Nobody waits for it.
    std::process::exit(0);
}
