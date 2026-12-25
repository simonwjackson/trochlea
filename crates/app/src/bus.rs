//! The bus of his session, on which the programs of a desktop talk to each other.

use std::time::Duration;

use zbus::blocking::{Connection, connection::Builder};

/// Where it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Bus {
    #[default]
    His,
    /// That of a test.
    At(String),
}

impl Bus {
    fn builder(&self) -> zbus::Result<Builder<'_>> {
        match self {
            Self::His => Builder::session(),
            Self::At(address) => Builder::address(address.as_str()),
        }
    }

    pub(crate) fn connect(&self) -> zbus::Result<Connection> {
        self.builder()?.build()
    }

    /// Every call on this one has an answer within that time, or fails.
    pub(crate) fn connect_within(&self, time: Duration) -> zbus::Result<Connection> {
        self.builder()?.method_timeout(time).build()
    }
}
