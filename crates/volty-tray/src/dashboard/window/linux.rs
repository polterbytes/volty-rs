use std::{io, sync::mpsc, thread, time::Duration};

use crate::dashboard::live::{self, LiveDevice};

pub(in crate::dashboard) fn grouped_integer(value: u64) -> String {
    let digits = value.to_string();
    let mut result = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(digit);
    }
    result
}

pub(in crate::dashboard) struct LiveUpdate(pub(in crate::dashboard) Option<Vec<LiveDevice>>);

pub(in crate::dashboard) struct WindowSignals {
    updates: mpsc::Receiver<LiveUpdate>,
    stop: mpsc::Sender<()>,
}

impl WindowSignals {
    pub(in crate::dashboard) fn start(wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        let (send, updates) = mpsc::sync_channel(1);
        let (stop, stopped) = mpsc::channel();
        thread::Builder::new()
            .name("volty-dashboard-events".into())
            .spawn(move || loop {
                if send.send(LiveUpdate(live::read())).is_err() {
                    break;
                }
                wake();
                if !matches!(
                    stopped.recv_timeout(Duration::from_secs(5)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            })?;
        Ok(Self { updates, stop })
    }
    pub(in crate::dashboard) fn take_live(&self) -> Option<LiveUpdate> {
        self.updates.try_recv().ok()
    }
}

impl Drop for WindowSignals {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}
