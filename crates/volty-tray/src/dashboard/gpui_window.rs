#[cfg(feature = "ui-preview")]
mod control_preview;
mod controls;
mod history;
mod manage;
mod physical_pixels;
mod settings;
mod tokens;
mod typography;

use std::{borrow::Cow, cell::RefCell, error::Error, rc::Rc, sync::Arc};

use gpui::{
    div, img, prelude::*, px, rgb, size, App, Bounds, Context, Div, FontWeight, Hsla, RenderImage,
    TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowControlArea, WindowOptions,
};
use gpui_component::{
    button::{Button, ButtonVariants},
    IconName, Root, Theme, ThemeMode,
};
use tokens::{
    Colors, ACCENT_WIDTH, BORDER_WIDTH, PANEL_GAP, PANEL_PADDING, PANEL_RADIUS, SECTION_GAP,
};

use controls::{button, icon, icon_button, segment, segmented};

use crate::config::AppTheme;

use self::physical_pixels::snap_stroke_width;
use super::{
    live::LiveDevice,
    management::DashboardBackend,
    window::{
        platform::{LiveUpdate, WindowSignals},
        worker::{Action, Confirmation, Reply, Snapshot, Worker},
        Page, WINDOW_TITLE,
    },
};

use typography::{Heading, LABEL_WEIGHT};

#[cfg(feature = "ui-preview")]
pub(super) struct Preview {
    pub(super) size: Option<[u32; 2]>,
    pub(super) live: Vec<LiveDevice>,
    pub(super) cleanup: bool,
    pub(super) invalid_settings: bool,
    pub(super) typography: bool,
    pub(super) controls: bool,
    pub(super) history_state: Option<HistoryPreview>,
    pub(super) settings_section: Option<SettingsPreview>,
}

#[cfg(feature = "ui-preview")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HistoryPreview {
    ReadingsExpanded,
    ReadingsCollapsed,
    ChartExpanded,
    SparseMouse,
}

#[cfg(feature = "ui-preview")]
#[derive(Clone, Copy)]
pub(super) enum SettingsPreview {
    Appearance,
    BatteryColors,
    Startup,
}

// GPUI centers on the full display. Leave room on both sides for the Windows taskbar.
fn default_height(display_height: u32) -> u32 {
    display_height.saturating_sub(112).clamp(460, 800)
}

#[test]
fn full_hd_height_respects_windows_scaling() {
    assert_eq!(default_height(1080), 800);
    assert_eq!(default_height(864), 752);
    assert_eq!(default_height(720), 608);
    assert_eq!(default_height(540), 460);
}

pub(super) fn open(
    backend: DashboardBackend,
    days: u32,
    page: Page,
    #[cfg(feature = "ui-preview")] preview: Option<Preview>,
) -> Result<(), Box<dyn Error>> {
    if !page.is_available() {
        return Err("This page requires the battery dashboard.".into());
    }
    let (wake, events) = async_channel::bounded(1);
    let wake = move || {
        let _ = wake.try_send(());
    };
    let signals = backend
        .is_local()
        .then(|| WindowSignals::start(wake.clone()))
        .transpose()?;
    let theme = backend.config().unwrap_or_default().app_theme;
    let backend = Arc::new(backend);
    let worker = Worker::start(wake.clone(), Arc::clone(&backend))?;
    let settings = settings::State::new(wake, Arc::clone(&backend))?;
    let (dimensions, title) = (None::<[u32; 2]>, WINDOW_TITLE);
    #[cfg(feature = "ui-preview")]
    let (dimensions, title) = preview.as_ref().map_or((dimensions, title), |preview| {
        let size = preview.size.or(if preview.controls {
            Some([1000, 760])
        } else if preview.typography {
            Some([900, 835])
        } else {
            None
        });
        (size, "Volty UI Preview (Loading)")
    });
    let mut brand = image::load_from_memory_with_format(
        include_bytes!("../../assets/dashboard/brand.png"),
        image::ImageFormat::Png,
    )?
    .into_rgba8();
    for pixel in brand.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let brand = Arc::new(RenderImage::new(vec![image::Frame::new(brand)]));

    let open_result = Rc::new(RefCell::new(None));
    let result = Rc::clone(&open_result);
    let app = gpui_platform::application().with_assets(controls::ControlIcons);
    app.run(move |cx| {
        gpui_component::init(cx);
        let fonts: [&[u8]; 3] = [
            include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
            include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
            include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
        ];
        if let Err(error) = cx
            .text_system()
            .add_fonts(fonts.into_iter().map(Cow::Borrowed).collect())
        {
            *result.borrow_mut() = Some(error);
            cx.quit();
            return;
        }
        let [width, height] = dimensions.unwrap_or_else(|| {
            let display = cx.primary_display().map(|d| d.bounds().size);
            let height = display.map(|s| f32::from(s.height) as u32).unwrap_or(1080);
            [1240, default_height(height)]
        });
        let bounds = Bounds::centered(None, size(px(width as f32), px(height as f32)), cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let open_result = Rc::clone(&result);
        cx.spawn(async move |cx| {
            let opened = cx
                .open_window(
                    WindowOptions {
                        #[cfg(target_os = "linux")]
                        app_id: Some("volty".into()),
                        titlebar: Some(TitlebarOptions {
                            appears_transparent: true,
                            title: Some(title.into()),
                            ..Default::default()
                        }),
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        window_min_size: Some(size(px(660.), px(460.))),
                        ..Default::default()
                    },
                    move |window, cx| {
                        #[cfg(target_os = "linux")]
                        window.set_window_title(title);
                        let view = cx.new(|cx: &mut Context<Dashboard>| {
                            // Start Tab navigation inside the GPUI component root.
                            let focus = cx.focus_handle();
                            window.focus(&focus, cx);
                            let mut dashboard = Dashboard {
                                focus,
                                worker,
                                settings,
                                signals,
                                live: None,
                                live_at: None,
                                theme,
                                days,
                                page,
                                #[cfg(feature = "ui-preview")]
                                fixture: None,
                                #[cfg(feature = "ui-preview")]
                                controls: None,
                                brand,
                                show_font_license: false,
                                snapshot: None,
                                loading: false,
                                refresh_pending: false,
                                busy: false,
                                close_after_export: false,
                                status: None,
                                confirmation: None,
                                history: history::State::new(),
                                manage: Default::default(),
                            };
                            #[cfg(feature = "ui-preview")]
                            if let Some(preview) = preview {
                                dashboard.live = Some(preview.live);
                                dashboard.controls =
                                    preview.controls.then(control_preview::State::default);
                                dashboard.fixture = Some(Fixture {
                                    typography: preview.typography,
                                    cleanup: preview.cleanup,
                                    title_ready: false,
                                });
                                dashboard.settings.configure_preview(
                                    preview.invalid_settings,
                                    preview.settings_section,
                                );
                                dashboard.history.configure_preview(preview.history_state);
                            }
                            dashboard.refresh();
                            if matches!(page, Page::Settings | Page::About)
                                && !dashboard.standalone_preview()
                            {
                                dashboard.set_page(page);
                            }
                            dashboard.sync_theme(window, cx);
                            cx.observe_window_appearance(window, |this, window, cx| {
                                this.sync_theme(window, cx);
                                cx.notify();
                            })
                            .detach();
                            let weak = cx.weak_entity();
                            window.on_window_should_close(cx, move |window, cx| {
                                weak.update(cx, |this, cx| this.can_close(window, cx))
                                    .unwrap_or(true)
                            });
                            cx.spawn_in(window, async move |weak, cx| {
                                while events.recv().await.is_ok() {
                                    if cx
                                        .update(|window, cx| {
                                            weak.update(cx, |this, cx| this.update(window, cx))
                                        })
                                        .is_err()
                                    {
                                        break;
                                    }
                                }
                            })
                            .detach();
                            cx.spawn_in(window, async move |weak, cx| loop {
                                cx.background_executor()
                                    .timer(std::time::Duration::from_secs(60))
                                    .await;
                                if cx
                                    .update(|_, cx| {
                                        weak.update(cx, |this, cx| {
                                            if this.page == Page::History {
                                                cx.notify();
                                            }
                                        })
                                    })
                                    .is_err()
                                {
                                    break;
                                }
                            })
                            .detach();
                            dashboard
                        });
                        cx.new(|cx| Root::new(view, window, cx))
                    },
                )
                .await;
            if let Err(error) = opened {
                *open_result.borrow_mut() = Some(error);
                cx.update(|cx| cx.quit());
                return;
            }
            cx.update(|cx| cx.activate(true));
        })
        .detach();
    });
    if let Some(error) = open_result.take() {
        return Err(error.into());
    }
    Ok(())
}

#[cfg(feature = "ui-preview")]
struct Fixture {
    typography: bool,
    cleanup: bool,
    title_ready: bool,
}

struct Dashboard {
    focus: gpui::FocusHandle,
    brand: Arc<RenderImage>,
    show_font_license: bool,
    worker: Worker,
    settings: settings::State,
    signals: Option<WindowSignals>,
    history: history::State,
    manage: manage::State,
    theme: AppTheme,
    days: u32,
    page: Page,
    #[cfg(feature = "ui-preview")]
    fixture: Option<Fixture>,
    #[cfg(feature = "ui-preview")]
    controls: Option<control_preview::State>,
    live: Option<Vec<LiveDevice>>,
    live_at: Option<i64>,
    snapshot: Option<Arc<Snapshot>>,
    loading: bool,
    refresh_pending: bool,
    busy: bool,
    close_after_export: bool,
    status: Option<Result<String, String>>,
    confirmation: Option<Confirmation>,
}

impl Dashboard {
    fn standalone_preview(&self) -> bool {
        #[cfg(feature = "ui-preview")]
        {
            self.controls.is_some() || self.fixture.as_ref().is_some_and(|f| f.typography)
        }
        #[cfg(not(feature = "ui-preview"))]
        {
            false
        }
    }

    fn refresh(&mut self) {
        if self.standalone_preview() {
            return;
        }
        if self.loading {
            self.refresh_pending = true;
        } else {
            match self.worker.load(self.days, self.page == Page::Manage) {
                Ok(()) => self.loading = true,
                Err(error) => self.status = Some(Err(error.to_string())),
            }
        }
    }

    fn request(&mut self, action: Action) {
        if !self.busy {
            match self.worker.send(action) {
                Ok(()) => {
                    self.status = None;
                    self.busy = true;
                }
                Err(error) => self.status = Some(Err(error.to_string())),
            }
        }
    }

    fn update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(signals) = &self.signals {
            #[cfg(windows)]
            let changed = signals.take_change();
            #[cfg(windows)]
            let live = signals.take_live(|| {});
            #[cfg(target_os = "linux")]
            let live = signals.take_live();
            #[cfg(target_os = "linux")]
            let changed = live.is_some();
            #[cfg(windows)]
            let pending: Vec<_> = signals.receive.try_iter().collect();
            if let Some(LiveUpdate(live)) = live {
                self.live_at = crate::history::unix_now().ok();
                self.live = live;
            }
            if changed {
                self.refresh();
            }
            #[cfg(windows)]
            for signal in pending {
                use super::window::platform::Signal;
                match signal {
                    Signal::Activate => {
                        window.activate_window();
                        self.refresh();
                    }
                    Signal::Navigate(page) => {
                        window.activate_window();
                        self.navigate(page, window, cx);
                        self.refresh();
                    }
                    Signal::Shutdown => {
                        if self.can_close(window, cx) {
                            window.remove_window();
                            return;
                        }
                    }
                    Signal::Appearance(theme) => {
                        self.theme = theme;
                        self.sync_theme(window, cx);
                    }
                }
            }
        }
        while let Some((days, result)) = self.worker.snapshot() {
            self.loading = false;
            if days == self.days {
                match result {
                    Ok(snapshot) => {
                        self.history.install(&snapshot.data, self.live.as_deref());
                        self.snapshot = Some(Arc::new(snapshot));
                    }
                    Err(error) => self.status = Some(Err(error)),
                }
            }
            if std::mem::take(&mut self.refresh_pending) {
                self.refresh();
            }
        }
        #[cfg(feature = "ui-preview")]
        if self
            .fixture
            .as_mut()
            .is_some_and(|f| std::mem::take(&mut f.cleanup))
        {
            self.request(Action::PreviewCleanup(
                super::management::CleanupKind::OlderThan,
                7,
            ));
        }
        while let Some(result) = self.worker.poll() {
            self.busy = false;
            match result {
                Ok(Reply::Confirm(confirmation)) => self.confirmation = Some(confirmation),
                Ok(Reply::Done(message, refresh)) => {
                    self.status = message.map(Ok);
                    if refresh {
                        self.refresh();
                    }
                }
                Err(failure) => {
                    self.status = Some(Err(failure.message));
                    if failure.refresh {
                        self.refresh();
                    }
                }
            }
        }
        while let Some(result) = self.worker.exported() {
            self.history.exporting = false;
            self.status = Some(result);
        }
        self.poll_settings(window, cx);
        if !self.history.exporting
            && std::mem::take(&mut self.close_after_export)
            && self.can_close(window, cx)
        {
            window.remove_window();
        }
        cx.notify();
    }

    fn navigate(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == page || (page != Page::About && !self.intercept_settings(page, window, cx))
        {
            return;
        }
        self.set_page(page);
        self.sync_theme(window, cx);
        cx.notify();
    }

    fn set_page(&mut self, page: Page) {
        self.page = if page == Page::About {
            self.settings.open_about();
            Page::Settings
        } else {
            page
        };
        match self.page {
            Page::Manage => self.refresh(),
            Page::Settings => self.settings.load(),
            _ => {}
        }
    }

    fn sync_theme(&self, window: &mut Window, cx: &mut App) {
        let dark = self.dark(window);
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(window),
            cx,
        );
        let palette = Colors::new(dark);
        let theme = Theme::global_mut(cx);
        theme.font_family = typography::FAMILY.into();
        theme.colors.primary = palette.accent;
        theme.colors.popover = palette.canvas;
        theme.colors.popover_foreground = palette.text;
        theme.colors.switch = palette.border.blend(palette.muted.opacity(0.35));
        theme.colors.switch_thumb = if dark {
            palette.canvas
        } else {
            palette.surface
        };
    }

    fn dark(&self, window: &Window) -> bool {
        let theme = if self.page == Page::Settings {
            self.settings.theme().unwrap_or(self.theme)
        } else {
            self.theme
        };
        match theme {
            AppTheme::Light => false,
            AppTheme::Dark => true,
            AppTheme::System => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        }
    }
}

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Colors::new(self.dark(window));
        #[cfg(feature = "ui-preview")]
        if (self.standalone_preview() || self.snapshot.is_some() || self.status.is_some())
            && (self.page != Page::Settings || self.settings.ready())
            && !self.busy
        {
            if let Some(fixture) = self.fixture.as_mut().filter(|f| !f.title_ready) {
                fixture.title_ready = true;
                let page = if self.controls.is_some() {
                    "Controls"
                } else if fixture.typography {
                    "Typography"
                } else {
                    match self.page {
                        Page::Settings if self.settings.is_about() => "About",
                        Page::Settings => "Settings",
                        _ => "Dashboard",
                    }
                };
                window.set_window_title(&format!("Volty UI Preview — {page}"));
            }
        }
        let root = div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(palette.surface)
            .text_color(palette.text)
            .font_family(typography::FAMILY)
            .text_size(typography::BODY)
            // Seed Tab navigation without intercepting native caption mouse events.
            .child(
                div()
                    .absolute()
                    .size_0()
                    .track_focus(&self.focus)
                    .tab_index(-1)
                    .tab_stop(false),
            );
        let scale = window.scale_factor();
        let title_drag = div()
            .id("title-bar-drag")
            .flex_1()
            .min_w(px(48.))
            .h_full()
            .window_control_area(WindowControlArea::Drag);
        #[cfg(target_os = "linux")]
        let title_drag = title_drag.on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|_, event: &gpui::MouseDownEvent, window, _| {
                if event.click_count > 1 {
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
            }),
        );
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(49.))
            .bg(palette.surface)
            .border_b(snap_stroke_width(BORDER_WIDTH, scale))
            .border_color(palette.panel_border())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .font_family(typography::DISPLAY)
                    .font_weight(Heading::TitleBar.weight())
                    .text_size(Heading::TitleBar.size())
                    .child(img(self.brand.clone()).size(px(22.)))
                    .child("Volty"),
            )
            .when(!self.standalone_preview(), |header| {
                header.children(
                    [
                        (Page::History, "Battery history", "icons/history.svg"),
                        (Page::Manage, "Manage data", "icons/data.svg"),
                        (Page::Settings, "Settings", "icons/settings.svg"),
                    ]
                    .into_iter()
                    .filter(|(page, _, _)| page.is_available())
                    .map(|(page, label, glyph)| {
                        let active = self.page == page;
                        let ink = if active {
                            palette.accent
                        } else {
                            palette.muted
                        };
                        let wide = window.viewport_size().width >= px(800.);
                        Button::new(label)
                            .custom(controls::button_style(
                                palette,
                                cx,
                                if active {
                                    palette.selected()
                                } else {
                                    palette.surface
                                },
                                ink,
                            ))
                            .border(BORDER_WIDTH)
                            .border_color(palette.surface.opacity(0.))
                            .focus(move |style| style.border_color(palette.accent))
                            .rounded(tokens::CONTROL_RADIUS)
                            .h(px(32.))
                            .px_3()
                            .mr_1()
                            .flex_none()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(typography::BODY)
                                    .font_weight(LABEL_WEIGHT)
                                    .text_color(ink)
                                    .when(wide, |row| {
                                        row.child(
                                            gpui::svg().path(glyph).size(px(16.)).text_color(ink),
                                        )
                                    })
                                    .child(label),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.navigate(page, window, cx);
                            }))
                    }),
                )
            })
            .child(title_drag)
            .children(
                [
                    ("minimize", WindowControlArea::Min),
                    ("maximize", WindowControlArea::Max),
                    ("close", WindowControlArea::Close),
                ]
                .map(|(id, area)| window_control(id, area, palette, window.is_maximized(), cx)),
            );
        #[cfg(feature = "ui-preview")]
        if self.fixture.as_ref().is_some_and(|f| f.typography) {
            return root.child(header).child(typography(palette));
        }
        #[cfg(feature = "ui-preview")]
        if let Some(controls) = &self.controls {
            return root
                .child(header)
                .child(controls.render(palette, window, cx));
        }
        let content = match self.page {
            Page::History => self.history_page(palette, window, cx),
            Page::Manage => self.manage_page(palette, window, cx),
            Page::Settings | Page::About => self.settings_page(palette, window, cx),
        };
        root.child(header)
            .when_some(
                self.status
                    .as_ref()
                    .and_then(|status| status.as_ref().err()),
                |root, error| {
                    root.child(
                        div()
                            .px_4()
                            .py_1()
                            .text_color(palette.danger)
                            .child(error.clone()),
                    )
                },
            )
            .child(div().flex_1().min_h_0().child(content))
            .when_some(
                self.status.as_ref().and_then(|status| status.as_ref().ok()),
                |root, message| {
                    root.child(
                        panel(palette)
                            .absolute()
                            .right_4()
                            .bottom_4()
                            .when(self.page == Page::Settings, |toast| toast.bottom(px(60.)))
                            .max_w(px(400.))
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .shadow_md()
                            .child(left_accent(palette.accent))
                            .child(div().min_w_0().child(message.clone()))
                            .child(
                                icon_button("dismiss-status", IconName::Close, palette, true, cx)
                                    .tooltip("Dismiss message")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.status = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                },
            )
            .when(self.confirmation.is_some(), |root| {
                root.child(self.confirmation_view(palette, cx))
            })
    }
}

fn window_control(
    id: &'static str,
    area: WindowControlArea,
    palette: Colors,
    maximized: bool,
    _cx: &mut Context<Dashboard>,
) -> impl IntoElement {
    let id = if area == WindowControlArea::Max && maximized {
        "restore"
    } else {
        id
    };
    let close = area == WindowControlArea::Close;
    let control = div()
        .id(id)
        .window_control_area(area)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(46.))
        .h_full()
        .text_color(palette.text)
        .text_size(px(10.))
        .hover(move |style| {
            if close {
                #[cfg(target_os = "linux")]
                {
                    style.bg(if palette.dark {
                        rgb(0x9a2637)
                    } else {
                        rgb(0xff99a4)
                    })
                }
                #[cfg(not(target_os = "linux"))]
                {
                    style.bg(rgb(0xc42b1c)).text_color(rgb(0xffffff))
                }
            } else {
                style.bg(palette.raised)
            }
        })
        .active(move |style| {
            if close {
                #[cfg(target_os = "linux")]
                {
                    style.bg(if palette.dark {
                        rgb(0x74202e)
                    } else {
                        rgb(0xf07d8a)
                    })
                }
                #[cfg(not(target_os = "linux"))]
                {
                    style.bg(rgb(0xa61e14)).text_color(rgb(0xffffff))
                }
            } else {
                style.bg(palette.raised.blend(palette.text.opacity(0.10)))
            }
        });
    let control = control.child(window_control_icon(area, maximized, palette));
    #[cfg(target_os = "linux")]
    let control = control.on_click(_cx.listener(move |this, _, window, cx| match area {
        WindowControlArea::Min => window.minimize_window(),
        WindowControlArea::Max => window.zoom_window(),
        WindowControlArea::Close => {
            if this.can_close(window, cx) {
                window.remove_window();
            }
        }
        WindowControlArea::Drag => {}
    }));
    control
}

fn window_control_icon(
    area: WindowControlArea,
    maximized: bool,
    _palette: Colors,
) -> impl IntoElement {
    #[cfg(target_os = "linux")]
    {
        let ink = _palette.text;
        match area {
            WindowControlArea::Min => div().w(px(10.)).h(px(1.)).bg(ink),
            WindowControlArea::Max if maximized => div()
                .relative()
                .w(px(12.))
                .h(px(12.))
                .child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .left(px(1.))
                        .w(px(8.))
                        .h(px(8.))
                        .border(BORDER_WIDTH)
                        .border_color(ink),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(1.))
                        .right(px(1.))
                        .w(px(8.))
                        .h(px(8.))
                        .border(BORDER_WIDTH)
                        .border_color(ink),
                ),
            WindowControlArea::Max => div()
                .w(px(11.))
                .h(px(11.))
                .border(BORDER_WIDTH)
                .border_color(ink),
            WindowControlArea::Close => div()
                .text_size(px(18.))
                .font_weight(gpui::FontWeight::LIGHT)
                .child("×"),
            WindowControlArea::Drag => div(),
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let glyph = match area {
            WindowControlArea::Min => "\u{e921}",
            WindowControlArea::Max if maximized => "\u{e923}",
            WindowControlArea::Max => "\u{e922}",
            WindowControlArea::Close => "\u{e8bb}",
            WindowControlArea::Drag => "",
        };
        div()
            .font_family("Segoe MDL2 Assets")
            .text_size(px(10.))
            .child(glyph)
    }
}

fn left_accent(color: Hsla) -> Div {
    div()
        .absolute()
        .left_0()
        .top_1()
        .bottom_1()
        .w(ACCENT_WIDTH)
        .rounded_full()
        .bg(color)
}

fn section() -> Div {
    div().flex().flex_col().gap(PANEL_GAP)
}

fn divided_section(p: Colors) -> Div {
    section()
        .border_t(BORDER_WIDTH)
        .border_color(p.panel_border())
        .pt(PANEL_PADDING)
}

fn panel(p: Colors) -> Div {
    section()
        .p(PANEL_PADDING)
        .bg(p.surface)
        .border(BORDER_WIDTH)
        .border_color(p.panel_border())
        .rounded(PANEL_RADIUS)
}

fn heading(label: impl Into<gpui::SharedString>, role: Heading) -> Div {
    div()
        .font_family(typography::DISPLAY)
        .text_size(role.size())
        .font_weight(role.weight())
        .child(label.into())
}

fn caption(label: impl Into<gpui::SharedString>, p: Colors) -> Div {
    div()
        .text_size(typography::CAPTION)
        .text_color(p.muted)
        .child(label.into())
}

fn numeric_caption(label: impl Into<gpui::SharedString>, p: Colors) -> Div {
    caption(label, p).font(typography::tabular_font(FontWeight::NORMAL))
}

fn metric(value: impl Into<gpui::SharedString>, compact: bool) -> Div {
    div()
        .text_size(typography::metric_size(compact))
        .font(typography::tabular_font(typography::EMPHASIS_WEIGHT))
        .child(value.into())
}

fn about(p: Colors, brand: Arc<RenderImage>, license: bool, cx: &mut Context<Dashboard>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(SECTION_GAP)
        .child(
            section()
                .p_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(img(brand).size(px(40.)))
                        .child(div().child(heading("Volty", Heading::Page)).child(caption(
                            concat!("Polterbytes · Version ", env!("CARGO_PKG_VERSION")),
                            p,
                        ))),
                )
                .child(
                    "Volty monitors the battery level of supported devices from the system tray.",
                )
                .child(caption(
                    "Volty is built and maintained by Philipp Polterauer.",
                    p,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            button("documentation", "Documentation", p, false, true, cx).on_click(
                                |_, _, cx| cx.open_url("https://polterbytes.github.io/volty-rs/"),
                            ),
                        )
                        .child(
                            button("github", "Star on GitHub", p, false, true, cx).on_click(
                                |_, _, cx| cx.open_url("https://github.com/polterbytes/volty-rs"),
                            ),
                        ),
                ),
        )
        .child(
            divided_section(p)
                .min_h_0()
                .items_start()
                .child(
                    button(
                        "font-license-toggle",
                        "Inter font license",
                        p,
                        false,
                        true,
                        cx,
                    )
                    .child(icon(
                        if license {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        },
                        p.text,
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_font_license = !this.show_font_license;
                        cx.notify();
                    })),
                )
                .when(license, |panel| {
                    panel.child(caption(include_str!("../../assets/fonts/Inter-OFL.txt"), p))
                }),
        )
}

#[cfg(feature = "ui-preview")]
fn typography(p: Colors) -> Div {
    let segoe = "Segoe UI";
    let variants = [
        (
            "A",
            segoe,
            "12 px regular",
            12.,
            FontWeight::NORMAL,
            p.muted,
        ),
        (
            "B",
            segoe,
            "Higher contrast · 12 px regular",
            12.,
            FontWeight::NORMAL,
            p.text,
        ),
        (
            "C",
            segoe,
            "Heavier · 12 px semibold",
            12.,
            FontWeight::SEMIBOLD,
            p.muted,
        ),
        (
            "D",
            segoe,
            "Larger · 13 px regular",
            13.,
            FontWeight::NORMAL,
            p.muted,
        ),
        (
            "E",
            "Tahoma",
            "12 px regular",
            12.,
            FontWeight::NORMAL,
            p.muted,
        ),
        (
            "F",
            "Verdana",
            "Previous · 12 px regular",
            12.,
            FontWeight::NORMAL,
            p.muted,
        ),
        (
            "G",
            "Calibri",
            "12 px regular",
            12.,
            FontWeight::NORMAL,
            p.muted,
        ),
        (
            "H",
            typography::FAMILY,
            "Body · 14 px regular",
            f32::from(typography::BODY),
            FontWeight::NORMAL,
            p.muted,
        ),
    ];
    div().flex_1().min_h_0().child(
        div()
            .id("typography-scroll")
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(heading("Typography comparison", Heading::Page))
                    .children(variants.chunks(2).map(|row| {
                        div().flex().gap_3().children(row.iter().map(
                            |&(id, family, treatment, size, weight, color)| {
                                panel(p)
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(heading(
                                                format!("{id} · {family}"),
                                                Heading::Label,
                                            ))
                                            .child(caption(treatment, p)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .font_family(family)
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_baseline()
                                                    .justify_between()
                                                    .child(heading(
                                                        "Battery trend",
                                                        Heading::Section,
                                                    ))
                                                    .child(
                                                        heading("52%", Heading::Page)
                                                            .text_color(p.accent),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .text_color(color)
                                                    .text_size(px(size))
                                                    .font_weight(weight)
                                                    .children(["100%", "75%", "50%", "25%", "0%"]),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .text_color(color)
                                                    .text_size(px(size))
                                                    .font_weight(weight)
                                                    .children([
                                                        "24 Nov", "26 Nov", "28 Nov", "30 Nov",
                                                    ]),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .text_color(color)
                                                    .text_size(px(size))
                                                    .font_weight(weight)
                                                    .children([
                                                        "Studio headset",
                                                        "52% · Stale (26 Nov, 08:40)",
                                                    ]),
                                            ),
                                    )
                            },
                        ))
                    })),
            ),
    )
}
