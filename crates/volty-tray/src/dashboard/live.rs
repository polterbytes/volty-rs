//! Session-local, disposable projection of the monitor's current device state.
//! The tray process is the only writer. No live readings are stored on disk here.

#[cfg(windows)]
pub(crate) use super::live_windows::{read, LivePublisher};
#[cfg(target_os = "linux")]
pub(crate) use crate::linux_desktop::read_live as read;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) struct LiveDevice {
    pub(crate) identity: String,
    pub(crate) name: String,
    pub(crate) reading: Option<LiveReading>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) struct LiveReading {
    pub(crate) level: LiveLevel,
    pub(crate) charging: bool,
    pub(crate) remaining_seconds: Option<u64>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) enum LiveLevel {
    Exact(u8),
    Estimated(u8),
    Unavailable,
}

impl LiveLevel {
    pub(crate) fn value(self) -> Option<u8> {
        match self {
            Self::Exact(value) | Self::Estimated(value) => Some(value),
            Self::Unavailable => None,
        }
    }
}
