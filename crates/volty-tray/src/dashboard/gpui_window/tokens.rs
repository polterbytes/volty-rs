use gpui::{px, rgb, Hsla, Pixels, Rems};

pub(super) const PAGE_PADDING: Rems = Rems(1.);

pub(super) const SECTION_GAP: Rems = Rems(0.75);
pub(super) const PANEL_GAP: Rems = Rems(0.5);
pub(super) const PANEL_PADDING: Rems = Rems(0.75);
pub(super) const PANEL_RADIUS: Rems = Rems(0.5);
pub(super) const CONTROL_RADIUS: Pixels = px(6.);
pub(super) const SEGMENT_GAP: Rems = Rems(0.25);
pub(super) const SEGMENT_INSET: Rems = Rems(0.125);
pub(super) const BORDER_WIDTH: Pixels = px(1.);
pub(super) const ACCENT_WIDTH: Pixels = px(3.);

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Colors {
    pub(super) canvas: Hsla,
    pub(super) surface: Hsla,
    pub(super) raised: Hsla,
    pub(super) border: Hsla,
    pub(super) text: Hsla,
    pub(super) muted: Hsla,
    pub(super) accent: Hsla,
    pub(super) danger: Hsla,
    pub(super) dark: bool,
}

impl Colors {
    pub(super) fn new(dark: bool) -> Self {
        let color = |value| rgb(value).into();
        if dark {
            Self {
                canvas: color(0x101115),
                surface: color(0x17181e),
                raised: color(0x24262f),
                border: color(0x363943),
                text: color(0xf4f5fa),
                muted: color(0xa5a8b8),
                accent: color(0xa7afff),
                danger: color(0xff99a4),
                dark,
            }
        } else {
            Self {
                canvas: color(0xf3f4f8),
                surface: color(0xffffff),
                raised: color(0xeceef5),
                border: color(0xd8dbe5),
                text: color(0x191b27),
                muted: color(0x565c70),
                accent: color(0x494abe),
                danger: color(0xa42637),
                dark,
            }
        }
    }

    pub(super) fn selected(self) -> Hsla {
        self.surface
            .blend(self.accent.opacity(if self.dark { 0.15 } else { 0.11 }))
    }

    pub(super) fn panel_border(self) -> Hsla {
        self.border.opacity(0.75)
    }
}
