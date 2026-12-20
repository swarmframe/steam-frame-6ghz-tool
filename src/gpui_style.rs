use gpui_kit::{
    Div, ElementId, InteractiveElement, ParentElement, SharedString, Styled, div, px, rgb,
    base::StyledExt, relative, rgba, prelude::*,
};
use gpui_kit::component::{
    Disableable, Icon, Sizable, button::Button, scroll::{Scrollable, ScrollableElement},
    spinner::Spinner, theme::{Theme, ThemeMode},
};

pub(crate) const CANVAS: u32 = 0xf7f6fa;
pub(crate) const SURFACE: u32 = 0xffffff;
pub(crate) const INSET: u32 = 0xfaf9fd;
pub(crate) const BORDER: u32 = 0xe5dfed;
pub(crate) const INK: u32 = 0x271f36;
pub(crate) const MUTED: u32 = 0x645a74;
pub(crate) const ACCENT: u32 = 0x6d42b3;
pub(crate) const TINT: u32 = 0xeee6fa;
pub(crate) const ERROR: u32 = 0xb42318;
pub(crate) const WARNING: u32 = 0x8a4b08;
pub(crate) const SUCCESS: u32 = 0x176b43;

pub(crate) fn apply_theme(cx: &mut gpui_kit::App) {
    Theme::change(ThemeMode::Light, None, cx);
    let theme = Theme::global_mut(cx);
    let colors = &mut theme.colors;
    colors.background = rgb(SURFACE).into();
    colors.foreground = rgb(INK).into();
    colors.muted = rgb(INSET).into();
    colors.muted_foreground = rgb(MUTED).into();
    colors.border = rgb(BORDER).into();
    colors.input = rgb(0xbdb1cb).into();
    colors.ring = rgb(ACCENT).into();
    colors.accent = rgb(TINT).into();
    colors.accent_foreground = rgb(ACCENT).into();
    colors.primary = rgb(ACCENT).into();
    colors.primary_hover = rgb(0x5e34a2).into();
    colors.primary_active = rgb(0x4e298c).into();
    colors.primary_foreground = rgb(SURFACE).into();
    colors.button_primary = colors.primary;
    colors.button_primary_hover = colors.primary_hover;
    colors.button_primary_active = colors.primary_active;
    colors.button_primary_foreground = colors.primary_foreground;
    colors.button = rgb(SURFACE).into();
    colors.button_hover = rgb(INSET).into();
    colors.button_active = rgb(TINT).into();
    colors.button_foreground = rgb(INK).into();
    colors.popover = rgb(SURFACE).into();
    colors.popover_foreground = rgb(INK).into();
    colors.list_active = rgb(TINT).into();
    colors.list_active_border = rgb(ACCENT).into();
    colors.list_hover = rgb(INSET).into();
    colors.scrollbar_thumb = rgb(0xc9bfd6).into();
    colors.scrollbar_thumb_hover = rgb(0xa797ba).into();
    colors.selection = rgb(0xe4d5f8).into();
    theme.tokens = theme.colors.into();
    theme.font_size = px(14.);
    theme.radius = px(7.);
    theme.shadow = false;
    // Windows UI font overrides can contain a visible space glyph (issue #5).
    theme.font_family = "Segoe UI".into();
    Theme::sync_base(cx);
}

pub(crate) fn page(id: &'static str) -> Scrollable<gpui_kit::Stateful<Div>> {
    div().id(id).size_full().flex().flex_col().items_center()
        .p_5().gap_3().overflow_y_scrollbar()
}

pub(crate) fn card() -> Div {
    div().w_full().max_w(px(940.)).flex().flex_col().gap_3().p_4()
        .bg(rgb(SURFACE)).border_1().border_color(rgb(BORDER)).rounded(px(12.))
}

pub(crate) fn overlay() -> Div {
    div().absolute().inset_0().occlude().bg(rgba(0x23163766)).p_4()
        .flex().items_center().justify_center()
}

pub(crate) fn label(text: impl Into<SharedString>) -> Div {
    div().text_size(px(14.)).line_height(relative(1.4)).text_color(rgb(INK)).child(text.into())
}

pub(crate) fn heading(text: impl Into<SharedString>) -> Div {
    label(text).text_size(px(16.)).font_semibold()
}

pub(crate) fn muted(text: impl Into<SharedString>) -> Div {
    label(text).text_size(px(13.)).text_color(rgb(MUTED))
}

pub(crate) fn button(id: impl Into<ElementId>, disabled: bool) -> Button {
    Button::new(id).small().h(px(32.)).min_w(px(32.)).rounded(px(7.))
        .disabled(disabled).tab_stop(!disabled)
        .when(disabled, |button| {
            button.cursor_not_allowed().bg(rgb(0xf1eef5))
                .border_color(rgb(BORDER)).text_color(rgb(0x80768b))
        })
        .when(!disabled, |button| button.cursor_pointer())
}

pub(crate) fn loading_button(id: impl Into<ElementId>, disabled: bool, loading: bool) -> Button {
    button(id, disabled || loading).loading(loading)
}

pub(crate) fn refresh_icon() -> Icon {
    Icon::default().data(include_bytes!("../assets/refresh.svg"))
}

pub(crate) fn progress_slot(loading: bool) -> Div {
    div().size(px(16.)).flex_shrink_0().flex().items_center().justify_center()
        .when(loading, |slot| slot.child(Spinner::new().small().color(rgb(ACCENT).into())))
}
