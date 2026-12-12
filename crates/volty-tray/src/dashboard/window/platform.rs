use chrono::{DateTime, Datelike, Local, NaiveDateTime, TimeZone, Timelike};

#[cfg(target_os = "linux")]
pub(in crate::dashboard) use super::linux::{grouped_integer, LiveUpdate, WindowSignals};
#[cfg(windows)]
pub(in crate::dashboard) use super::windows::{grouped_integer, LiveUpdate, Signal, WindowSignals};

pub(in crate::dashboard) fn date(timestamp: i64) -> String {
    format_date(timestamp, false)
}

pub(in crate::dashboard) fn exact_date(timestamp: i64) -> String {
    format_date(timestamp, true)
}

fn format_date(timestamp: i64, with_seconds: bool) -> String {
    let Some(time) = local_time(timestamp) else {
        return "—".to_owned();
    };
    let mut date = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        time.year(),
        time.month(),
        time.day(),
        time.hour(),
        time.minute()
    );
    if with_seconds {
        use std::fmt::Write;
        let _ = write!(date, ":{:02}", time.second());
        {
            let offset = (unix_time(&time) - timestamp) / 60;
            let sign = if offset < 0 { '-' } else { '+' };
            let minutes = offset.unsigned_abs();
            let _ = write!(date, " UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60);
        }
    }
    date
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub(in crate::dashboard) fn summary_date(timestamp: i64) -> String {
    let Some(time) = local_time(timestamp) else {
        return "—".to_owned();
    };
    format!(
        "{} {}, {:02}:{:02}",
        time.day(),
        MONTHS[(time.month() - 1) as usize],
        time.hour(),
        time.minute()
    )
}

fn local_time(timestamp: i64) -> Option<NaiveDateTime> {
    Local
        .timestamp_opt(timestamp, 0)
        .single()
        .map(|time| time.naive_local())
}

fn utc_time(timestamp: i64) -> Option<NaiveDateTime> {
    DateTime::from_timestamp(timestamp, 0).map(|time| time.naive_utc())
}

fn unix_time(time: &NaiveDateTime) -> i64 {
    time.and_utc().timestamp()
}

fn local_timestamp(time: NaiveDateTime) -> Option<i64> {
    Local
        .from_local_datetime(&time)
        .earliest()
        .map(|time| time.timestamp())
}

pub(in crate::dashboard) fn midnight_guides(start: i64, end: i64) -> Vec<i64> {
    const DAY: i64 = 86_400;
    let Some(wall_start) = local_time(start).as_ref().map(unix_time) else {
        return vec![];
    };
    let Some(wall_end) = local_time(end).as_ref().map(unix_time) else {
        return vec![];
    };
    let first = wall_start.div_euclid(DAY) * DAY;
    (first..=wall_end)
        .step_by(DAY as usize)
        .filter_map(|wall| {
            let local = utc_time(wall)?;
            local_timestamp(local).filter(|&at| {
                (start..=end).contains(&at) && local_time(at).as_ref().map(unix_time) == Some(wall)
            })
        })
        .collect()
}

pub(in crate::dashboard) fn chart_ticks(start: i64, end: i64, width: f32) -> Vec<(i64, String)> {
    const HOUR: i64 = 3600;
    const DAY: i64 = 24 * HOUR;
    let Some(wall_start) = local_time(start).as_ref().map(unix_time) else {
        return vec![];
    };
    let span = (end - start).max(1);
    let spacing = span as f64 * 82.0 / f64::from(width.max(82.0));
    let monthly = span > 60 * DAY;
    let hourly = span <= 2 * DAY;
    let step = if span <= 4 * HOUR {
        [1, 5, 10, 15, 30, 60]
            .into_iter()
            .map(|n| n * 60)
            .find(|&step| step as f64 >= spacing)
            .unwrap_or(HOUR)
    } else if hourly {
        [1, 2, 3, 4, 6, 8, 12, 24]
            .into_iter()
            .map(|n| n * HOUR)
            .find(|&step| step as f64 >= spacing)
            .unwrap_or(DAY)
    } else {
        [1, 2, 3, 5, 7, 14]
            .into_iter()
            .map(|n| n * DAY)
            .find(|&step| step as f64 >= spacing)
            .unwrap_or(14 * DAY)
    };
    let month_step = (spacing / (28 * DAY) as f64).ceil().max(1.0) as i64;
    let mut local = if monthly {
        let Some(time) = utc_time(wall_start) else {
            return vec![];
        };
        time.date()
            .with_day(1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap()
    } else {
        let Some(time) = utc_time(wall_start.div_euclid(step) * step) else {
            return vec![];
        };
        time
    };
    let mut ticks: Vec<(i64, String)> = Vec::new();
    loop {
        let wall = unix_time(&local);
        if wall > end.saturating_add(2 * DAY) {
            break;
        }
        if let Some(at) = local_timestamp(local).filter(|&at| {
            (start..=end).contains(&at) && local_time(at).as_ref().map(unix_time) == Some(wall)
        }) {
            let text = if monthly {
                format!("{} {}", MONTHS[(local.month() - 1) as usize], local.year())
            } else if hourly {
                format!("{:02}:{:02}", local.hour(), local.minute())
            } else {
                format!("{} {}", local.day(), MONTHS[(local.month() - 1) as usize])
            };
            let spaced = ticks
                .last()
                .is_none_or(|(last, _)| (at - last) as f64 >= spacing * 0.82);
            if spaced && !ticks.iter().any(|(_, label)| *label == text) {
                ticks.push((at, text));
            }
        }
        if monthly {
            let Some(next) = local.checked_add_months(chrono::Months::new(month_step as u32))
            else {
                break;
            };
            local = next;
        } else if let Some(next) = utc_time(wall.saturating_add(step)) {
            local = next;
        } else {
            break;
        }
    }
    ticks
}

#[cfg(test)]
mod tick_tests {
    use super::*;

    #[test]
    fn midnight_guides_are_independent_of_label_spacing() {
        let start = 1_792_824_400; // A range spanning the autumn DST transition in Europe.
        let end = start + 7 * 86_400;
        let guides = midnight_guides(start, end);
        assert!((6..=8).contains(&guides.len()));
        assert!(guides.iter().all(|&at| {
            local_time(at)
                .is_some_and(|time| time.hour() == 0 && time.minute() == 0 && time.second() == 0)
        }));
        assert!(guides.len() > chart_ticks(start, end, 300.).len());
    }

    #[test]
    fn chart_ticks_are_calendar_aligned_unique_and_width_aware() {
        let end = 1_795_845_600;
        for days in [1, 7, 30, 365] {
            let start = end - days * 86_400;
            let narrow = chart_ticks(start, end, 390.0);
            let wide = chart_ticks(start, end, 1050.0);
            assert!(!narrow.is_empty());
            assert!(narrow.len() <= wide.len());
            assert!(wide.windows(2).all(|pair| pair[0].0 < pair[1].0));
            let mut seen = std::collections::HashSet::new();
            for (at, label) in wide {
                assert!((start..=end).contains(&at));
                assert!(seen.insert(label));
                let local = local_time(at).unwrap();
                assert_eq!(local.minute(), 0);
                if days > 1 {
                    assert_eq!(local.hour(), 0);
                }
                if days == 365 {
                    assert_eq!(local.day(), 1);
                }
            }
        }
    }
}
