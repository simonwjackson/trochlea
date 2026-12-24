//! What a lookup with yt-dlp needs from here. yt-dlp is a program of its own and sends its own requests. They reach the
//! same server from the same address, so they take their turn in the same queue, with the same visitor id.

use trochlea_core::Trouble;

use crate::{queue::Kind, youtube::YouTube};

const MARK: &str = "\"VISITOR_DATA\":\"";

impl YouTube {
    /// Runs something that asks YouTube by itself, when nobody else of this app asks. The next request comes two
    /// seconds after it at the earliest.
    ///
    /// # Errors
    /// None today: refusals of streams are remembered where streams are found.
    pub fn turn_for_streams(&self, ask: &mut dyn FnMut()) -> Result<(), Trouble> {
        let _turn = self.shared.queue.turn(Kind::Streams, self.urgency())?;
        ask();
        Ok(())
    }

    /// The visitor id that this installation keeps. Reading a video brings one when there is none.
    #[must_use]
    pub fn visitor(&self) -> Option<String> {
        self.shared.memory.read(|kept| kept.visitor.clone())
    }

    /// Keeps the id that a page gives to a new visitor. One that is there is never replaced: a new one would be a way
    /// around a refusal.
    pub(crate) fn keep_visitor(&self, page: &str) {
        if self.visitor().is_some() {
            return;
        }
        let id = page
            .find(MARK)
            .and_then(|at| page[at + MARK.len()..].split('"').next())
            .filter(|id| !id.is_empty() && !id.contains('\\'));
        if let Some(id) = id {
            self.shared
                .memory
                .change(|kept| kept.visitor = Some(id.to_owned()));
        }
    }
}
