//! The network as one method, so that every reader can be tested without it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
}

impl Method {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Post => "POST",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    /// JSON, only for [`Method::Post`].
    pub body: Option<String>,
}

impl Request {
    #[must_use]
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: Method::Get,
            url: url.into(),
            headers: Vec::new(),
            body: None,
        }
    }
}

/// What came back, whatever its status. A redirect is an answer too: nothing follows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Why there is no answer at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NetTrouble {
    #[error("there is no network")]
    Offline,
    /// The network works, but the server said nothing in time, or broke off.
    #[error("no answer in time")]
    NoAnswer,
}

/// The way out. One request, one answer, and no retry: pauses belong to the queue.
pub trait Net: Send + Sync {
    /// # Errors
    /// When no answer came. An answer with a bad status is no error here.
    fn send(&self, request: Request) -> Result<Answer, NetTrouble>;
}

impl<N: Net + ?Sized> Net for std::sync::Arc<N> {
    fn send(&self, request: Request) -> Result<Answer, NetTrouble> {
        (**self).send(request)
    }
}
