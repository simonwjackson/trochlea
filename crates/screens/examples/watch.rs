//! Plays the minute of video that the tests make, in a real window: the real screens and the real player, without YouTube and
//! without a library.
//!
//! ```text
//! nix develop -c cargo run -p trochlea-screens --example watch [-- SECONDS]
//! ```
//!
//! It ends after so many seconds, or when he closes the window.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

#[allow(dead_code)]
#[path = "../tests/common/film.rs"]
mod film;

use std::{cell::RefCell, error::Error, rc::Rc, time::Duration};

use jiff::ZonedDateTime;
use trochlea_core::{Channel, ChannelId, Video, VideoId};
use trochlea_screens::{
    Screens, Setup,
    messages::{Ask, Tell},
    pages::Act,
};

fn video() -> Result<Video, Box<dyn Error>> {
    Ok(Video {
        id: VideoId::new("a-file-here")?,
        title: "A Minute of Numbers".to_owned(),
        channel: Channel {
            id: ChannelId::new("UCthis-computer-itself00")?,
            name: "This computer".to_owned(),
        },
        seconds: Some(60),
        published: None,
        was_live: false,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let lasts = std::env::args()
        .nth(1)
        .map(|word| word.parse())
        .transpose()?;
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg".into())
        .require_opengl_es_with_version(3, 0)
        .select()?;
    let asked: Rc<RefCell<Vec<Ask>>> = Rc::default();
    let writes = asked.clone();
    let screens = Rc::new(Screens::new(Setup {
        now: Box::new(ZonedDateTime::now),
        ask: Box::new(move |ask| writes.borrow_mut().push(ask)),
    })?);
    let cinema = film::Cinema::new(screens.frames());
    screens.act(Act::Watch(video()?));
    // Both sides hear each other twenty times a second. In the app they do at once.
    let ears = slint::Timer::default();
    let window = screens.clone();
    ears.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            for ask in asked.take() {
                println!("{ask:?}");
                match ask {
                    Ask::Watch(video) => cinema.open(video),
                    Ask::Control(control) => cinema.does(control),
                    _ => {}
                }
            }
            for playback in cinema.said() {
                window.tell(Tell::Playback(playback));
            }
        },
    );
    if let Some(seconds) = lasts {
        slint::Timer::single_shot(Duration::from_secs(seconds), || {
            let _ = slint::quit_event_loop();
        });
    }
    screens.run()?;
    println!("{:?}", screens.frames());
    Ok(())
}
