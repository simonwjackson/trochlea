//! Links of YouTube that he opens with the app (D46).

use trochlea_core::{ChannelId, Trouble};
use trochlea_screens::messages::{Link, Listing, Tell};
use trochlea_youtube::{Known, ListId, Meaning, YouTube};

use super::{Middle, lists::About};

/// Where a link leads.
enum Led {
    Video {
        known: Box<Known>,
        at_seconds: Option<u32>,
    },
    Channel(ChannelId),
    Playlist(ListId),
    /// Not to YouTube, or to something there that this app does not show.
    Elsewhere,
}

fn lead(youtube: &YouTube, link: &str) -> Result<Led, Trouble> {
    let video = |id, at_seconds| {
        let known = Box::new(youtube.video(&id)?);
        Ok(Led::Video { known, at_seconds })
    };
    match youtube.meaning(link)? {
        Meaning::Video { id, at_seconds } => video(id, at_seconds),
        // That one, and then it ends.
        Meaning::Short(id) => video(id, None),
        Meaning::Channel(id) => Ok(Led::Channel(id)),
        Meaning::Playlist(id) => Ok(Led::Playlist(id)),
        Meaning::Elsewhere => Ok(Led::Elsewhere),
    }
}

impl Middle {
    pub(crate) fn follow(&mut self, link: String) {
        self.watching.link = Some(link.clone());
        let (youtube, asked) = (self.youtube.clone(), link.clone());
        self.beside(
            self.asks_youtube("a link"),
            move || lead(&youtube, &asked),
            move |middle, led| {
                if middle.watching.link.as_ref() != Some(&link) {
                    return; // He opened another one since then.
                }
                middle.heard_from_the_network(&led);
                if led.is_ok() {
                    middle.watching.link = None;
                }
                match led {
                    Ok(Led::Video { known, at_seconds }) => {
                        let video = known.video.clone();
                        middle.watching.comes_from_a_link(*known, at_seconds);
                        middle.tell(Tell::Link(Link::Video(video)));
                    }
                    Ok(Led::Channel(id)) => middle.tell(Tell::Link(Link::Channel(id))),
                    Ok(Led::Playlist(id)) => middle.show_list(About::Playlist {
                        id,
                        name: String::new(),
                    }),
                    Ok(Led::Elsewhere) => middle.goes_elsewhere(link.clone()),
                    // The page of a playlist has a way to try again, and no other page can say what happened to a link.
                    Err(why) => middle.leads_to_a_playlist(String::new(), Listing::Trouble(why)),
                }
            },
        );
    }

    /// He presses "Try again" on the page of a link that did not work.
    pub(crate) fn follow_again(&mut self) {
        if let Some(link) = self.watching.link.take() {
            self.follow(link);
        }
    }

    /// The browser shows what this app does not. Nothing but an address may leave: a link comes from outside, and must not
    /// open a file or start a program.
    fn goes_elsewhere(&mut self, link: String) {
        if link.starts_with("https://") || link.starts_with("http://") {
            self.open_with_the_desktop(link);
        } else {
            self.leads_to_a_playlist(String::new(), Listing::Trouble(Trouble::NotFound));
        }
    }

    /// Opens the page of a playlist. The window asks for every other page, and not for this one: its videos come with it.
    /// So nobody else says that he left the video that was open.
    pub(crate) fn leads_to_a_playlist(&mut self, title: String, videos: Listing) {
        self.goes_to_a_page();
        self.tell(Tell::Link(Link::Playlist { title, videos }));
    }
}
