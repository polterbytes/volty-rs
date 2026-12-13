use crate::dashboard::live::{LiveDevice, LiveLevel, LiveReading};
use crate::notify::{charging, notification_sample, NotificationEngine, NotificationError};
use crate::{config::AppConfig, state::TrayDisplaySettings, tray::Pixmap};
use dbus::arg::PropMap;
use dbus::arg::Variant;
use dbus::blocking::{stdintf::org_freedesktop_dbus::RequestNameReply, Connection};
use dbus::channel::{MatchingReceiver, Sender as _};
use dbus::message::MatchRule;
use dbus_crossroads::{Crossroads, MethodErr};

use std::collections::BTreeMap;
use std::error::Error;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use std::time::{Duration, Instant};
use volty_battery::{BatteryLevel, DeviceId, SourceReading};

const POLL_INTERVAL: Duration = Duration::from_secs(30);
const EXPIRE_AFTER: Duration = Duration::from_secs(90);

#[derive(Clone, Copy)]
enum Action {
    Open(&'static str),
    Refresh,
    Quit,
}

const MENU_ACTIONS: &[(i32, &str, Action)] = &[
    #[cfg(feature = "dashboard")]
    (1, "Open dashboard", Action::Open("dashboard")),
    (4, "Settings", Action::Open("settings")),
    (2, "Refresh now", Action::Refresh),
    (3, "Quit", Action::Quit),
];

struct Device {
    reading: SourceReading,
    last_seen: Instant,
    stale: bool,
    notifications: NotificationEngine,
}

impl Device {
    fn summary(&self) -> String {
        let status = &self.reading.battery;
        let charge = match status.percentage {
            volty_battery::BatteryPercentage::Exact(value) => format!("{value}%"),
            volty_battery::BatteryPercentage::Estimated { value, .. } => format!("~{value}%"),
            volty_battery::BatteryPercentage::Unavailable => match status.level {
                BatteryLevel::Critical => "critical".into(),
                BatteryLevel::Low => "low".into(),
                BatteryLevel::Good => "good".into(),
                BatteryLevel::Full => "full".into(),
                BatteryLevel::Unknown => "unknown".into(),
            },
        };
        let state = if self.stale {
            " (stale)"
        } else if charging(status.state) {
            " (charging)"
        } else {
            ""
        };
        format!("{}: {charge}{state}", self.reading.label.display())
    }
}

const SERVICE: &str = "io.github.volty.Volty";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const MENU_PATH: &str = "/MenuBar";

type Layout = (i32, PropMap, Vec<Variant<Box<dyn dbus::arg::RefArg>>>);

struct Tray {
    actions: Vec<Action>,
    live: Vec<LiveDevice>,
    devices: Vec<String>,
    icon: Vec<Pixmap>,
    revision: u32,
}

impl Tray {
    fn menu_properties(&self, id: i32) -> Result<PropMap, MethodErr> {
        let mut properties = PropMap::new();
        match id {
            0 => {
                properties.insert(
                    "children-display".into(),
                    Variant(Box::new("submenu".to_owned())),
                );
            }
            5 => {
                properties.insert("type".into(), Variant(Box::new("separator".to_owned())));
            }
            1..=4 => {
                let (_, label, _) = MENU_ACTIONS
                    .iter()
                    .find(|(key, _, _)| *key == id)
                    .ok_or_else(|| MethodErr::failed("Unknown menu item"))?;
                properties.insert("label".into(), Variant(Box::new(label.to_string())));
            }
            _ => {
                let label = id
                    .checked_sub(6)
                    .and_then(|index| self.devices.get(index as usize))
                    .ok_or_else(|| MethodErr::failed("Unknown menu item"))?;
                properties.insert("label".into(), Variant(Box::new(label.replace('_', "__"))));
                properties.insert("enabled".into(), Variant(Box::new(false)));
            }
        }
        Ok(properties)
    }

    fn menu_ids(&self) -> impl Iterator<Item = i32> + '_ {
        (6..6 + self.devices.len() as i32)
            .chain([5])
            .chain(MENU_ACTIONS.iter().map(|item| item.0))
    }

    fn layout(&self, id: i32, depth: i32, names: &[String]) -> Result<Layout, MethodErr> {
        let mut properties = self.menu_properties(id)?;
        properties.retain(|name, _| names.is_empty() || names.contains(name));
        let children = if id == 0 && depth != 0 {
            self.menu_ids()
                .map(|id| {
                    self.layout(id, 0, names)
                        .map(|item| Variant(Box::new(item) as Box<dyn dbus::arg::RefArg>))
                })
                .collect::<Result<_, _>>()?
        } else {
            Vec::new()
        };
        Ok((id, properties, children))
    }

    fn click(&mut self, id: i32, event: &str) {
        if event == "clicked" {
            if let Some((_, _, action)) = MENU_ACTIONS.iter().find(|(key, _, _)| *key == id) {
                self.actions.push(*action);
            }
        }
    }
}

pub(crate) fn read_live() -> Option<Vec<LiveDevice>> {
    use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;
    let connection = Connection::new_session().ok()?;
    let json: String = connection
        .with_proxy(SERVICE, ITEM_PATH, Duration::from_secs(2))
        .get(ITEM, "VoltyLiveDevices")
        .ok()?;
    serde_json::from_str(&json).ok()
}

pub(crate) fn notify_preferences() {
    // The dashboard also works when the tray is not running.
    if let Ok(session) = Connection::new_session() {
        let proxy = session.with_proxy(SERVICE, ITEM_PATH, Duration::from_secs(2));
        let _ = proxy.method_call::<(), _, _, _>(SERVICE, "ReloadPreferences", ());
    }
}

fn export_tray(session: &Connection, tray: Arc<Mutex<Tray>>) {
    type State = Arc<Mutex<Tray>>;
    type Event = (i32, String, Variant<Box<dyn dbus::arg::RefArg>>, u32);
    let mut server = Crossroads::new();
    let item = server.register(ITEM, |interface| {
        interface
            .property("VoltyLiveDevices")
            .get(|_, tray: &mut State| {
                serde_json::to_string(&tray.lock().unwrap().live).map_err(|e| MethodErr::failed(&e))
            });
        interface
            .property("Id")
            .get(|_, _: &mut State| Ok("volty".to_owned()));
        interface
            .property("Title")
            .get(|_, _: &mut State| Ok("Volty".to_owned()));
        interface
            .property("Category")
            .get(|_, _: &mut State| Ok("Hardware".to_owned()));
        interface
            .property("Status")
            .get(|_, _: &mut State| Ok("Active".to_owned()));
        interface
            .property("WindowId")
            .get(|_, _: &mut State| Ok(0_i32));
        interface
            .property("ItemIsMenu")
            .get(|_, _: &mut State| Ok(false));
        interface
            .property("Menu")
            .get(|_, _: &mut State| Ok(dbus::Path::from(MENU_PATH)));
        interface
            .property("IconName")
            .get(|_, _: &mut State| Ok(String::new()));
        interface
            .property("IconPixmap")
            .get(|_, tray: &mut State| Ok(tray.lock().unwrap().icon.clone()));
        for name in [
            "IconThemePath",
            "OverlayIconName",
            "AttentionIconName",
            "AttentionMovieName",
        ] {
            interface
                .property(name)
                .get(|_, _: &mut State| Ok(String::new()));
        }
        for name in ["OverlayIconPixmap", "AttentionIconPixmap"] {
            interface
                .property(name)
                .get(|_, _: &mut State| Ok(Vec::<Pixmap>::new()));
        }
        interface.property("ToolTip").get(|_, tray: &mut State| {
            let description = tray
                .lock()
                .unwrap()
                .devices
                .join("\n")
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            Ok((
                String::new(),
                Vec::<Pixmap>::new(),
                "Volty".to_owned(),
                description,
            ))
        });
        interface.signal::<(), _>("NewIcon", ());
        interface.signal::<(), _>("NewToolTip", ());
        interface.method(
            "Activate",
            ("x", "y"),
            (),
            |_, tray: &mut State, _: (i32, i32)| {
                tray.lock().unwrap().actions.push(MENU_ACTIONS[0].2);
                Ok(())
            },
        );
        for method in ["ContextMenu", "SecondaryActivate"] {
            interface.method(method, ("x", "y"), (), |_, _: &mut State, _: (i32, i32)| {
                Ok(())
            });
        }
        interface.method(
            "Scroll",
            ("delta", "orientation"),
            (),
            |_, _: &mut State, _: (i32, String)| Ok(()),
        );
    });
    let menu = server.register(MENU, |interface| {
        interface
            .property("Version")
            .get(|_, _: &mut State| Ok(3_u32));
        interface
            .property("TextDirection")
            .get(|_, _: &mut State| Ok("ltr".to_owned()));
        interface
            .property("Status")
            .get(|_, _: &mut State| Ok("normal".to_owned()));
        interface
            .property("IconThemePath")
            .get(|_, _: &mut State| Ok(Vec::<String>::new()));
        interface.signal::<(u32, i32), _>("LayoutUpdated", ("revision", "parent"));
        interface.method(
            "GetLayout",
            ("parentId", "recursionDepth", "propertyNames"),
            ("revision", "layout"),
            |_, tray: &mut State, (id, depth, names): (i32, i32, Vec<String>)| {
                let tray = tray.lock().unwrap();
                Ok((tray.revision, tray.layout(id, depth, &names)?))
            },
        );
        interface.method(
            "GetGroupProperties",
            ("ids", "propertyNames"),
            ("properties",),
            |_, tray: &mut State, (mut ids, names): (Vec<i32>, Vec<String>)| {
                let tray = tray.lock().unwrap();
                if ids.is_empty() {
                    ids.extend(std::iter::once(0).chain(tray.menu_ids()));
                }
                let properties = ids
                    .into_iter()
                    .filter_map(|id| {
                        let mut properties = tray.menu_properties(id).ok()?;
                        properties.retain(|name, _| names.is_empty() || names.contains(name));
                        Some((id, properties))
                    })
                    .collect::<Vec<_>>();
                Ok((properties,))
            },
        );
        interface.method(
            "GetProperty",
            ("id", "name"),
            ("value",),
            |_, tray: &mut State, (id, name): (i32, String)| {
                let value = tray
                    .lock()
                    .unwrap()
                    .menu_properties(id)?
                    .remove(&name)
                    .ok_or_else(|| MethodErr::failed("Unknown menu property"))?;
                Ok((value,))
            },
        );
        interface.method(
            "Event",
            ("id", "eventId", "data", "timestamp"),
            (),
            |_, tray: &mut State, (id, event, _, _): Event| {
                tray.lock().unwrap().click(id, &event);
                Ok(())
            },
        );
        interface.method(
            "EventGroup",
            ("events",),
            ("idErrors",),
            |_, tray: &mut State, (events,): (Vec<Event>,)| {
                let mut tray = tray.lock().unwrap();
                let mut errors = Vec::new();
                for (id, event, _, _) in events {
                    if tray.menu_properties(id).is_ok() {
                        tray.click(id, &event);
                    } else {
                        errors.push(id);
                    }
                }
                Ok((errors,))
            },
        );
        interface.method(
            "AboutToShow",
            ("id",),
            ("needUpdate",),
            |_, _: &mut State, _: (i32,)| Ok((false,)),
        );
        interface.method(
            "AboutToShowGroup",
            ("ids",),
            ("updatesNeeded", "idErrors"),
            |_, _: &mut State, _: (Vec<i32>,)| Ok((Vec::<i32>::new(), Vec::<i32>::new())),
        );
    });
    let preferences = server.register(SERVICE, |interface| {
        interface.method("ReloadPreferences", (), (), |_, tray: &mut State, ()| {
            tray.lock().unwrap().actions.push(Action::Refresh);
            Ok(())
        });
    });
    server.insert(ITEM_PATH, &[item, preferences], tray.clone());
    server.insert(MENU_PATH, &[menu], tray);
    session.start_receive(
        MatchRule::new_method_call(),
        Box::new(move |message, conn| {
            let _ = server.handle_message(message, conn);
            true
        }),
    );
}

fn register_tray(session: &Connection) {
    let message = dbus::Message::new_method_call(
        WATCHER,
        "/StatusNotifierWatcher",
        WATCHER,
        "RegisterStatusNotifierItem",
    )
    .expect("valid watcher method")
    .append1(SERVICE);
    // The watcher can query the item as part of registration.
    let _ = session.send(message);
}

fn emit(
    session: &Connection,
    path: &str,
    interface: &str,
    member: &str,
    args: impl dbus::arg::AppendAll,
) {
    let mut signal = dbus::Message::new_signal(path, interface, member).expect("valid tray signal");
    signal.append_all(args);
    let _ = session.send(signal);
}
pub(crate) fn run() -> Result<(), Box<dyn Error>> {
    let session = Connection::new_session()
        .map_err(|err| format!("Volty tray needs a desktop session bus: {err}"))?;
    if session.request_name(SERVICE, false, false, true)? != RequestNameReply::PrimaryOwner {
        eprintln!("Volty tray is already running in this session.");
        return Ok(());
    }

    let executable = std::env::current_exe()?;
    let tray = Arc::new(Mutex::new(Tray {
        actions: Vec::new(),
        live: Vec::new(),
        devices: vec!["Checking batteries…".into()],
        icon: crate::tray::pixmaps(
            None,
            false,
            &AppConfig::default(),
            &TrayDisplaySettings::default(),
        )?,
        revision: 0,
    }));
    export_tray(&session, tray.clone());
    let mut watcher_rule = MatchRule::new_signal("org.freedesktop.DBus", "NameOwnerChanged");
    watcher_rule.sender = Some("org.freedesktop.DBus".into());
    watcher_rule.path = Some("/org/freedesktop/DBus".into());
    session.add_match(
        watcher_rule,
        |(name, _, owner): (String, String, String), session, _| {
            if name != WATCHER {
                return true;
            }
            if owner.is_empty() {
                eprintln!("Volty: system tray unavailable; battery monitoring continues.");
            } else {
                register_tray(session);
            }
            true
        },
    )?;
    let bus = session.with_proxy(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        Duration::from_secs(2),
    );
    let (watcher_present,): (bool,) =
        bus.method_call("org.freedesktop.DBus", "NameHasOwner", (WATCHER,))?;
    if watcher_present {
        register_tray(&session);
    } else {
        eprintln!("Volty: system tray unavailable; battery monitoring continues.");
    }
    let (request, requests) = std::sync::mpsc::sync_channel(1);
    let (result, results) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut monitor = crate::linux::Monitor::new();
        let mut devices = BTreeMap::new();
        let notifications = Connection::new_session();
        if let Err(err) = &notifications {
            eprintln!("Volty: could not connect to the desktop notification bus: {err}");
        }
        while requests.recv().is_ok() {
            let config = AppConfig::load().unwrap_or_default();
            let display = refresh(
                &mut monitor,
                notifications.as_ref().ok(),
                &mut devices,
                &config,
            );
            let mut summaries = devices.values().map(Device::summary).collect::<Vec<_>>();
            if summaries.is_empty() {
                summaries.push("No batteries detected".into());
            }
            let icon = battery_icon(devices.values(), &config, &display).map_err(|e| e.to_string());
            let live = devices
                .values()
                .map(|device| {
                    use volty_battery::BatteryPercentage;
                    let battery = &device.reading.battery;
                    LiveDevice {
                        identity: device.reading.id.as_str().to_owned(),
                        name: device.reading.label.display(),
                        reading: (!device.stale).then_some(LiveReading {
                            level: match battery.percentage {
                                BatteryPercentage::Exact(n) => LiveLevel::Exact(n),
                                BatteryPercentage::Estimated { value, .. } => {
                                    LiveLevel::Estimated(value)
                                }
                                BatteryPercentage::Unavailable => LiveLevel::Unavailable,
                            },
                            charging: charging(battery.state),
                            remaining_seconds: None,
                        }),
                    }
                })
                .collect();
            if result.send((summaries, icon, live)).is_err() {
                break;
            }
        }
    });
    let mut dashboards: Vec<Child> = Vec::new();
    let mut next_poll = Instant::now();
    let mut polling = false;
    loop {
        match results.try_recv() {
            Ok((summaries, icon, live)) => {
                polling = false;
                let mut state = tray.lock().unwrap();
                state.live = live;
                if state.devices != summaries {
                    state.devices = summaries;
                    state.revision = state.revision.wrapping_add(1);
                    emit(
                        &session,
                        MENU_PATH,
                        MENU,
                        "LayoutUpdated",
                        (state.revision, 0_i32),
                    );
                    emit(&session, ITEM_PATH, ITEM, "NewToolTip", ());
                }
                match icon {
                    Ok(icon) if state.icon != icon => {
                        state.icon = icon;
                        emit(&session, ITEM_PATH, ITEM, "NewIcon", ());
                    }
                    Err(error) => eprintln!("Volty: could not render tray icon: {error}"),
                    _ => {}
                }
                dashboards.retain_mut(|child| matches!(child.try_wait(), Ok(None)));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Err("Volty battery monitor stopped unexpectedly".into());
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
        if !polling && Instant::now() >= next_poll {
            request.try_send(())?;
            polling = true;
            next_poll = Instant::now() + POLL_INTERVAL;
        }
        let wait = if polling {
            Duration::from_millis(100)
        } else {
            next_poll.saturating_duration_since(Instant::now())
        };
        session.process(wait)?;
        for action in std::mem::take(&mut tray.lock().unwrap().actions) {
            match action {
                Action::Refresh => next_poll = Instant::now(),
                Action::Open(page) => match Command::new(&executable)
                    .arg(page)
                    .stdin(Stdio::null())
                    .spawn()
                {
                    Ok(child) => dashboards.push(child),
                    Err(err) => eprintln!("Volty: could not open {page}: {err}"),
                },
                Action::Quit => return Ok(()),
            }
        }
    }
}

fn refresh(
    monitor: &mut crate::linux::Monitor,
    session: Option<&Connection>,
    devices: &mut BTreeMap<DeviceId, Device>,
    config: &AppConfig,
) -> TrayDisplaySettings {
    let result = monitor.poll();
    let now = Instant::now();
    devices.retain(|_, device| {
        device.stale = true;
        now.duration_since(device.last_seen) < EXPIRE_AFTER
    });
    let (mut readings, warnings) = match result {
        Ok(result) => result,
        Err(err) => {
            eprintln!("Volty: battery poll failed: {err}");
            return TrayDisplaySettings::default();
        }
    };
    for warning in warnings {
        eprintln!("Volty: {warning}");
    }
    let state = match crate::state::DeviceState::open_local() {
        Ok(state) => state,
        Err(error) => {
            eprintln!("Volty: could not read device preferences: {error}");
            return TrayDisplaySettings::default();
        }
    };
    match state.monitored_devices() {
        Ok(monitored) => {
            readings.retain(|reading| monitored.get(reading.id.as_str()) != Some(&false));
            devices.retain(|id, _| monitored.get(id.as_str()) != Some(&false));
        }
        Err(error) => {
            eprintln!("Volty: could not read monitoring preferences: {error}");
            return TrayDisplaySettings::default();
        }
    }
    if let Err(err) = crate::history::record_readings(&readings, &state) {
        eprintln!("Volty: could not record battery history: {err}");
    }
    for reading in readings {
        let device = devices.entry(reading.id.clone()).or_insert_with(|| Device {
            reading: reading.clone(),
            last_seen: now,
            stale: false,
            notifications: NotificationEngine::default(),
        });
        device.reading = reading;
        device.last_seen = now;
        device.stale = false;
        if let Err(error) = device.notifications.set_config(config) {
            eprintln!("Volty: {error}");
            continue;
        }
        if let Some(session) = session {
            notify(session, device, now);
        }
    }
    state.tray_display().unwrap_or_default()
}

fn notify(session: &Connection, device: &mut Device, now: Instant) {
    let Some(sample) = notification_sample(&device.reading.battery) else {
        return;
    };
    let body = device
        .summary()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let result =
        device
            .notifications
            .update_with(&device.reading.label.display(), sample, now, |_, _| {
                dispatch_notification(session, &body)
            });
    if let Err(err) = result {
        eprintln!("Volty: could not show low battery notification: {err}");
    }
}

pub(crate) fn dispatch_notification(
    session: &Connection,
    body: &str,
) -> Result<(), NotificationError> {
    session
        .with_proxy(
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            Duration::from_secs(2),
        )
        .method_call::<(u32,), _, _, _>(
            "org.freedesktop.Notifications",
            "Notify",
            (
                "Volty",
                0_u32,
                "battery-caution",
                "Low battery",
                body,
                Vec::<String>::new(),
                PropMap::new(),
                -1_i32,
            ),
        )
        .map(|_| ())
        .map_err(|err| NotificationError::new(err.to_string()))
}

fn battery_icon<'a>(
    devices: impl Iterator<Item = &'a Device>,
    config: &AppConfig,
    display: &TrayDisplaySettings,
) -> Result<Vec<Pixmap>, Box<dyn Error>> {
    let selected = devices
        .filter(|device| !device.stale)
        .map(|device| {
            let battery = &device.reading.battery;
            let level = battery.percentage.value();
            let priority = level.unwrap_or(match battery.level {
                BatteryLevel::Critical => 5,
                BatteryLevel::Low => 20,
                BatteryLevel::Good => 50,
                BatteryLevel::Full => 100,
                BatteryLevel::Unknown => 101,
            });
            let pinned = display.pinned_device.as_deref() == Some(device.reading.id.as_str());
            ((!pinned, priority), level, charging(battery.state))
        })
        .min_by_key(|&(priority, _, _)| priority);
    let Some(((_, priority), level, charging)) = selected else {
        return Ok(crate::tray::pixmaps(None, false, config, display)?);
    };
    // A coarse battery level can drive the fill but must never become a numeric reading.
    if level.is_none() && priority <= 100 {
        let config = AppConfig {
            tray_icon_style: Some(crate::state::TrayIconStyle::Battery),
            show_percentage_in_battery_icon: false,
            ..config.clone()
        };
        return Ok(crate::tray::pixmaps(
            Some(priority),
            charging,
            &config,
            display,
        )?);
    }
    Ok(crate::tray::pixmaps(level, charging, config, display)?)
}
