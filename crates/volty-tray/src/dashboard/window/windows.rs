use std::{
    io,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, TryLockError,
    },
    thread,
};

use std::{ptr, sync::LazyLock};

use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_FAILED, WAIT_OBJECT_0},
    Globalization::{GetLocaleInfoEx, GetNumberFormatEx, LOCALE_SDECIMAL},
    System::Threading::{
        CreateEventW, OpenEventW, SetEvent, WaitForMultipleObjects, EVENT_MODIFY_STATE, INFINITE,
        SYNCHRONIZATION_SYNCHRONIZE,
    },
};

use super::super::live::{self, LiveDevice};
use crate::{
    config::{AppConfig, AppTheme},
    win32::to_wide,
};

const DATA_CHANGED: &str = "Local\\VoltyDashboardDataChanged";
const LIVE_CHANGED: &str = "Local\\VoltyLiveDevicesChanged";
const APPEARANCE_CHANGED: &str = "Local\\VoltyDashboardAppearanceChanged";

pub(crate) fn notify_dashboard() {
    signal_event(DATA_CHANGED);
}

pub(crate) fn notify_live() {
    signal_event(LIVE_CHANGED);
}

pub(crate) fn notify_appearance() {
    signal_event(APPEARANCE_CHANGED);
}

fn signal_event(name: &str) {
    let name = to_wide(name);
    // SAFETY: the name is NUL-terminated and only signaling access is requested.
    let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
    if let Ok(event) = Event::from_handle(handle) {
        // SAFETY: the event is live and opened with modify access.
        unsafe { SetEvent(event.handle()) };
    }
}

pub(in crate::dashboard) enum Signal {
    Activate,
    Navigate(super::Page),
    Shutdown,
    Appearance(AppTheme),
}

pub(in crate::dashboard) struct LiveUpdate(pub(in crate::dashboard) Option<Vec<LiveDevice>>);

struct Event(HANDLE);

// SAFETY: Win32 event handles support signaling and waiting from any thread.
// The wrapper closes the handle only after its last owner drops it.
unsafe impl Send for Event {}
// SAFETY: shared access only exposes the handle to thread-safe Win32 event operations.
unsafe impl Sync for Event {}

impl Event {
    fn handle(&self) -> HANDLE {
        self.0
    }

    fn open(name: &str) -> io::Result<Self> {
        let name = to_wide(name);
        // SAFETY: the name is NUL-terminated and valid for the duration of the call.
        Self::from_handle(unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) })
    }

    fn from_handle(handle: HANDLE) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: this wrapper uniquely owns the valid handle.
        unsafe { CloseHandle(self.0) };
    }
}

pub(in crate::dashboard) struct WindowSignals {
    pub(in crate::dashboard) receive: mpsc::Receiver<Signal>,
    stop: Arc<Event>,
    changed: Arc<AtomicBool>,
    live: Arc<Mutex<Option<LiveUpdate>>>,
}

impl WindowSignals {
    pub(in crate::dashboard) fn start(wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        let activation = Event::open(crate::DASHBOARD_ACTIVATION_EVENT)?;
        let shutdown = Event::open(crate::DASHBOARD_SHUTDOWN_EVENT)?;
        let settings = Event::open(crate::DASHBOARD_SETTINGS_ACTIVATION_EVENT)?;
        let about = Event::open(crate::DASHBOARD_ABOUT_ACTIVATION_EVENT)?;
        let named_event = |name| {
            let name = to_wide(name);
            // SAFETY: name is terminated and the remaining arguments select an auto-reset event.
            Event::from_handle(unsafe { CreateEventW(ptr::null(), 0, 0, name.as_ptr()) })
        };
        let changed_event = named_event(DATA_CHANGED)?;
        let live_event = named_event(LIVE_CHANGED)?;
        let appearance_event = named_event(APPEARANCE_CHANGED)?;
        // SAFETY: null pointers request default security attributes and an unnamed event.
        let stop = Arc::new(Event::from_handle(unsafe {
            CreateEventW(ptr::null(), 1, 0, ptr::null())
        })?);
        let thread_stop = Arc::clone(&stop);
        let changed = Arc::new(AtomicBool::new(false));
        let thread_changed = Arc::clone(&changed);
        let live = Arc::new(Mutex::new(None));
        let thread_live = Arc::clone(&live);
        let (send, receive) = mpsc::channel();
        thread::Builder::new()
            .name("volty-dashboard-events".to_owned())
            .spawn(move || {
                let update_live = || {
                    let state = live::read();
                    *thread_live.lock().unwrap() = Some(LiveUpdate(state));
                    wake();
                };
                let update_appearance = || {
                    if let Ok(config) = AppConfig::load() {
                        let _ = send.send(Signal::Appearance(config.app_theme));
                        wake();
                    }
                };
                update_live();
                update_appearance();
                let handles = [
                    thread_stop.handle(),
                    shutdown.handle(),
                    activation.handle(),
                    changed_event.handle(),
                    live_event.handle(),
                    appearance_event.handle(),
                    settings.handle(),
                    about.handle(),
                ];
                loop {
                    // SAFETY: all event handles stay valid for the lifetime of this thread.
                    match unsafe {
                        WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, INFINITE)
                    } {
                        WAIT_OBJECT_0 => break,
                        result if result == WAIT_OBJECT_0 + 1 => {
                            let _ = send.send(Signal::Shutdown);
                            wake();
                            break;
                        }
                        result if result == WAIT_OBJECT_0 + 2 => {
                            if send.send(Signal::Activate).is_err() {
                                break;
                            }
                            wake();
                            update_live();
                            update_appearance();
                        }
                        result if result == WAIT_OBJECT_0 + 3 => {
                            if !thread_changed.swap(true, Ordering::AcqRel) {
                                wake();
                            }
                        }
                        result if result == WAIT_OBJECT_0 + 4 => update_live(),
                        result if result == WAIT_OBJECT_0 + 5 => update_appearance(),
                        result if result == WAIT_OBJECT_0 + 6 || result == WAIT_OBJECT_0 + 7 => {
                            let page = if result == WAIT_OBJECT_0 + 6 {
                                super::Page::Settings
                            } else {
                                super::Page::About
                            };
                            if send.send(Signal::Navigate(page)).is_err() {
                                break;
                            }
                            wake();
                        }
                        WAIT_FAILED => {
                            eprintln!(
                                "Dashboard event wait failed: {}",
                                io::Error::last_os_error()
                            );
                            break;
                        }
                        result => {
                            eprintln!("Unexpected dashboard event wait result: {result}");
                            break;
                        }
                    }
                }
            })?;
        Ok(Self {
            receive,
            stop,
            changed,
            live,
        })
    }

    pub(in crate::dashboard) fn take_change(&self) -> bool {
        self.changed.swap(false, Ordering::AcqRel)
    }

    pub(in crate::dashboard) fn take_live(&self, wake: impl FnOnce()) -> Option<LiveUpdate> {
        match self.live.try_lock() {
            Ok(mut live) => live.take(),
            Err(TryLockError::WouldBlock) => {
                wake();
                None
            }
            Err(TryLockError::Poisoned(_)) => None,
        }
    }
}

impl Drop for WindowSignals {
    fn drop(&mut self) {
        // SAFETY: stop remains valid until both the window and the listener release it.
        unsafe { SetEvent(self.stop.0) };
    }
}

pub(in crate::dashboard) fn grouped_integer(value: u64) -> String {
    static DECIMAL_SEPARATOR: LazyLock<Vec<u16>> = LazyLock::new(|| {
        let mut buffer = [0; 8];
        // SAFETY: the null locale name selects the current user, and the buffer can hold the stated length.
        let len = unsafe {
            GetLocaleInfoEx(
                ptr::null(),
                LOCALE_SDECIMAL,
                buffer.as_mut_ptr(),
                buffer.len() as i32,
            )
        };
        buffer[..len.saturating_sub(1).max(0) as usize].to_vec()
    });
    let plain = value.to_string();
    let input = crate::win32::to_wide(&plain);
    let mut output = [0; 128];
    // SAFETY: input is NUL-terminated and the output buffer can hold the stated length.
    let len = unsafe {
        GetNumberFormatEx(
            ptr::null(),
            0,
            input.as_ptr(),
            ptr::null(),
            output.as_mut_ptr(),
            output.len() as i32,
        )
    };
    if len <= 1 || DECIMAL_SEPARATOR.is_empty() {
        return plain;
    }
    let output = &output[..len as usize - 1];
    let end = output
        .windows(DECIMAL_SEPARATOR.len())
        .rposition(|part| part == *DECIMAL_SEPARATOR)
        .unwrap_or(output.len());
    String::from_utf16_lossy(&output[..end])
}
