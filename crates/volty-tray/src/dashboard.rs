//! CLI orchestration for the native dashboard.

mod gpui_window;
pub(crate) mod live;
#[cfg(windows)]
mod live_windows;
mod management;
mod model;
#[cfg(feature = "ui-preview")]
mod preview;
mod window;

#[cfg(feature = "ui-preview")]
pub(crate) use preview::run as run_preview;
pub(crate) use window::Page;
#[cfg(windows)]
pub(crate) use window::{notify_appearance, notify_dashboard, WINDOW_TITLE};

use std::{error::Error, io, path::PathBuf};

use crate::history::HistoryStore;
use management::DashboardBackend;

// Explicit --days values start at one. Auto anchors each device to its own last reading.
const AUTO_DAYS: u32 = 0;
const AUTO_LOOKBACK_DAYS: u32 = 7;

const DASHBOARD_USAGE: &str =
    "Usage: volty dashboard [--settings | --about] [--days N] [--database PATH]

Opens the native battery history dashboard.

Options:
  --settings       Open native settings
  --about          Open About Volty
  --days N          Fixed number of days to include (default: fit recent device history)
  --database PATH   Open a specific SQLite database in read-only mode";

#[derive(Clone, Debug, PartialEq, Eq)]
struct DashboardOptions {
    days: u32,
    database: Option<PathBuf>,
    page: Page,
    help: bool,
}

impl Default for DashboardOptions {
    fn default() -> Self {
        Self {
            days: AUTO_DAYS,
            database: None,
            page: Page::History,
            help: false,
        }
    }
}

pub fn run_cli(args: &[String]) -> Result<(), Box<dyn Error>> {
    if !cfg!(feature = "dashboard") {
        return Err("The tray-only build provides the settings and about commands.".into());
    }
    let options = parse_args(args)?;
    if options.help {
        println!("{DASHBOARD_USAGE}");
        return Ok(());
    }
    open_window(options.page, options.days, options.database)
}

pub(crate) fn open_local_window(page: Page) -> Result<(), Box<dyn Error>> {
    open_window(page, AUTO_DAYS, None)
}

fn open_window(page: Page, days: u32, database: Option<PathBuf>) -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "linux")]
    crate::linux::require_display()?;
    let local = database.is_none();
    let launch = || {
        let path = database.map_or_else(HistoryStore::local_path, Ok)?;
        gpui_window::open(
            DashboardBackend::new(path, local),
            days,
            page,
            #[cfg(feature = "ui-preview")]
            None,
        )
    };
    #[cfg(windows)]
    if local {
        return crate::run_local_dashboard(page, launch);
    }
    launch()
}

fn parse_args(args: &[String]) -> Result<DashboardOptions, Box<dyn Error>> {
    let mut options = DashboardOptions::default();
    let mut index = 0;
    while index < args.len() {
        let argument = &args[index];
        match argument.as_str() {
            "-h" | "--help" | "help" => options.help = true,
            "--settings" => options.page = Page::Settings,
            "--about" => options.page = Page::About,
            "--days" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| usage_error("--days requires a value"))?;
                options.days = parse_days(value)?;
            }
            value if value.starts_with("--days=") => {
                options.days = parse_days(&value["--days=".len()..])?;
            }
            "--database" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| usage_error("--database requires a path"))?;
                options.database = Some(parse_path("--database", value)?);
            }
            value if value.starts_with("--database=") => {
                options.database = Some(parse_path("--database", &value["--database=".len()..])?);
            }
            other => return Err(usage_error(format!("unexpected argument {other:?}"))),
        }
        index += 1;
    }
    Ok(options)
}

fn parse_days(value: &str) -> Result<u32, Box<dyn Error>> {
    let days = value
        .parse::<u32>()
        .map_err(|_| usage_error(format!("invalid --days value {value:?}")))?;
    if days == 0 {
        return Err(usage_error("--days must be at least 1"));
    }
    Ok(days)
}

fn parse_path(option: &str, value: &str) -> Result<PathBuf, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Err(usage_error(format!("{option} requires a path")));
    }
    Ok(PathBuf::from(value))
}

fn usage_error(message: impl std::fmt::Display) -> Box<dyn Error> {
    io::Error::other(format!("{message}\n{DASHBOARD_USAGE}")).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_defaults_to_history_with_custom_days() {
        let options = parse_args(&["--days".to_owned(), "14".to_owned()]).unwrap();

        assert_eq!(options.page, Page::History);
        assert_eq!(options.days, 14);
    }

    #[test]
    fn settings_option_selects_the_settings_page() {
        let options = parse_args(&["--settings".to_owned()]).unwrap();

        assert_eq!(options.page, Page::Settings);
    }

    #[test]
    fn about_option_selects_the_about_page() {
        let options = parse_args(&["--about".to_owned()]).unwrap();
        assert_eq!(options.page, Page::About);
    }
}
