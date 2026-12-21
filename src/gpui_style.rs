use gpui_kit::{
    App, Asset, Div, ElementId, Img, InteractiveElement, IntoElement, ParentElement, RenderImage, SharedString,
    Stateful, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, img, px, rgb,
    base::StyledExt, relative, rgba, prelude::*,
};
use std::sync::Arc;
use gpui_kit::component::{
    Disableable, Icon, Sizable, button::Button, checkbox::Checkbox, scroll::{Scrollable, ScrollableElement},
    spinner::Spinner, theme::{Theme, ThemeMode}, tooltip::Tooltip,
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

struct AppLogo;

impl Asset for AppLogo {
    type Source = u32;
    type Output = Option<Arc<RenderImage>>;

    fn load(side: u32, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        cx.background_executor().spawn(async move {
            let original = image::load_from_memory_with_format(
                include_bytes!("../assets/app-icon.png"), image::ImageFormat::Png,
            ).ok()?.into_rgba8();
            let mut pixels = image::imageops::resize(&original, side, side, image::imageops::FilterType::Lanczos3);
            // GPUI's sprite atlas expects BGRA.
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
        })
    }
}

pub(crate) fn app_logo(size: f32) -> Img {
    img(move |window: &mut Window, cx: &mut App| {
        // Match the monitor's physical pixels before uploading the image to GPUI.
        let side = (size * window.scale_factor()).round() as u32;
        window.use_asset::<AppLogo>(&side.clamp(1, 560), cx).flatten().map(Ok)
    }).size(px(size)).flex_shrink_0()
}

pub(crate) fn update_badge(id: &'static str) -> impl IntoElement {
    div().id(id).test_support().absolute().top(px(-3.)).right(px(-3.))
        .size(px(10.)).rounded_full().border_1().border_color(rgb(SURFACE)).bg(rgb(ERROR))
}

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
    colors.button_danger = rgb(0xffeded).into();
    colors.button_danger_hover = rgb(0xffe0e0).into();
    colors.button_danger_active = rgb(0xf8cccc).into();
    colors.button_danger_foreground = rgb(ERROR).into();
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

pub(crate) fn status_line(id: &'static str, text: impl Into<SharedString>, color: u32) -> Stateful<Div> {
    let text = text.into();
    let inline: SharedString = text.lines().collect::<Vec<_>>().join(" · ").into();
    muted(inline).id(id).min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis()
        .text_color(rgb(color))
        .tooltip(move |window, cx| Tooltip::new(text.clone()).max_w(px(480.)).build(window, cx))
}

pub(crate) fn filter_checkbox(id: &'static str, label: &'static str) -> Checkbox {
    Checkbox::new(id).label(label).large().text_size(px(14.))
        .min_h(px(32.)).px_2().items_center().cursor_pointer().flex_shrink_0()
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

pub(crate) fn progress_indicator() -> Div {
    div().size(px(16.)).flex_shrink_0().flex().items_center().justify_center()
        .child(Spinner::new().small().color(rgb(ACCENT).into()))
}
