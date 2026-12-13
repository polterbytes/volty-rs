//! StatusNotifierItem pixmaps use network-order ARGB, independent of the panel icon theme.
#[path = "error.rs"]
mod error;
#[path = "icon.rs"]
mod icon;

pub(crate) use crate::linux::{set_start_on_boot_enabled, start_on_boot_enabled};
use crate::{
    config::{AppConfig, BatteryColorMap},
    state::{TrayDisplaySettings, TrayIconStyle, TrayIconTheme},
};
use error::TrayError;
use icon::IconTheme;

pub(crate) type Pixmap = (i32, i32, Vec<u8>);

fn theme(value: TrayIconTheme) -> IconTheme {
    match value {
        TrayIconTheme::Light => IconTheme::Light,
        TrayIconTheme::Dark | TrayIconTheme::System => IconTheme::Dark,
    }
}

pub(crate) fn render_settings_preview(
    percentage: u8,
    size: u32,
    colors: BatteryColorMap,
    background: TrayIconTheme,
    style: TrayIconStyle,
    show_percentage: bool,
) -> Result<Vec<u8>, String> {
    let mut bytes = icon::preview_rgba(
        percentage,
        size,
        colors,
        theme(background),
        style,
        show_percentage,
    )
    .map_err(|error| error.to_string())?;
    if background == TrayIconTheme::System {
        add_contrast(&mut bytes, size as usize);
    }
    Ok(bytes)
}

pub(crate) fn pixmaps(
    level: Option<u8>,
    charging: bool,
    config: &AppConfig,
    display: &TrayDisplaySettings,
) -> Result<Vec<Pixmap>, TrayError> {
    let background = config.tray_icon_theme.unwrap_or(display.icon_theme);
    let style = config.tray_icon_style.unwrap_or(display.icon_style);
    [16, 32]
        .into_iter()
        .map(|size| {
            let mut bytes = match level {
                Some(percent) => icon::preview_rgba(
                    percent,
                    size,
                    config.battery_color_map,
                    theme(background),
                    style,
                    config.show_percentage_in_battery_icon,
                )?,
                None => icon::unknown_battery_rgba(size, theme(background))?,
            };
            if background == TrayIconTheme::System {
                add_contrast(&mut bytes, size as usize);
            }
            if charging {
                add_charging_mark(&mut bytes, size as usize);
            }
            for pixel in bytes.as_chunks_mut::<4>().0 {
                pixel.rotate_right(1);
            }
            Ok((size as i32, size as i32, bytes))
        })
        .collect()
}

fn add_contrast(bytes: &mut [u8], width: usize) {
    // StatusNotifier hosts do not advertise panel background colors. Give
    // the light foreground a dark edge so it also works on light panels.
    let source = bytes.to_vec();
    for (i, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = i % width;
        let y = i / width;
        if pixel[3] < 64
            && (y.saturating_sub(1)..=(y + 1).min(width - 1)).any(|row| {
                (x.saturating_sub(1)..=(x + 1).min(width - 1))
                    .any(|col| source[4 * (row * width + col) + 3] >= 128)
            })
        {
            *pixel = [24, 28, 32, 220];
        }
    }
}

fn add_charging_mark(bytes: &mut [u8], size: usize) {
    let scale = size / 16;
    for (y, row) in ["  XX ", " XXX ", "XXXXX", "  XX ", " XX  "]
        .iter()
        .enumerate()
    {
        for (x, mark) in row.bytes().enumerate() {
            if mark != b'X' {
                continue;
            }
            for dx in 0..scale {
                for dy in 0..scale {
                    let index = 4 * ((y * scale + dy) * size + (11 + x) * scale + dx);
                    bytes[index..index + 4].copy_from_slice(&[255, 190, 20, 255]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_pixmaps_match_preview_in_network_argb_order() {
        let display = TrayDisplaySettings::default();
        for style in [TrayIconStyle::Battery, TrayIconStyle::Percentage] {
            let config = AppConfig {
                tray_icon_style: Some(style),
                ..AppConfig::default()
            };
            let icons = pixmaps(Some(63), false, &config, &display).unwrap();
            assert_ne!(icons, pixmaps(Some(63), true, &config, &display).unwrap());
            for (width, height, bytes) in icons {
                assert_eq!(width, height);
                let rgba = render_settings_preview(
                    63,
                    width as u32,
                    config.battery_color_map,
                    display.icon_theme,
                    style,
                    false,
                )
                .unwrap();
                for (pixel, &[r, g, b, a]) in
                    bytes.as_chunks::<4>().0.iter().zip(rgba.as_chunks::<4>().0)
                {
                    assert_eq!(*pixel, [a, r, g, b]);
                }
            }
        }
    }
}
