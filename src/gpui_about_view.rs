use crate::updates::{self, Check as UpdateCheck};

const ABOUT_README: &str = include_str!("../README.md");
const ABOUT_LOGO_SIZE: f32 = 112.;

struct AboutLogo;

impl Asset for AboutLogo {
    type Source = u32;
    type Output = Option<Arc<RenderImage>>;

    fn load(side: u32, cx: &mut gpui_kit::App) -> impl Future<Output = Self::Output> + Send + 'static {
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

impl Dashboard {
    fn show_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_headset_secrets(window, cx);
        self.modal = None;
        self.page = Page::About;
        cx.notify();
    }

    fn open_about_url(url: &'static str, cx: &mut Context<Self>) {
        cx.spawn(async move |_, cx| {
            let result = cx.background_executor().spawn(async move { open::that_detached(url) }).await;
            if result.is_err() {
                rfd::AsyncMessageDialog::new().set_title("无法打开浏览器")
                    .set_description(url).show().await;
            }
        }).detach();
    }

    fn about_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let logo = img(|window: &mut Window, cx: &mut gpui_kit::App| {
            // Match the monitor's physical pixels before uploading the image to GPUI.
            let side = (ABOUT_LOGO_SIZE * window.scale_factor()).round() as u32;
            window.use_asset::<AboutLogo>(&side.clamp(56, 560), cx).flatten().map(Ok)
        }).size(px(ABOUT_LOGO_SIZE));
        let (label, loading, current, available) = match self.data.update_check {
            UpdateCheck::Idle => ("检查更新", false, false, false),
            UpdateCheck::Checking(_) => ("检查更新", true, false, false),
            UpdateCheck::Failed => ("检查失败", false, false, false),
            UpdateCheck::Current => ("已是最新", false, true, false),
            UpdateCheck::Available => ("已有更新", false, false, true),
        };
        let disclaimer = ABOUT_README.lines()
            .skip_while(|line| line.trim() != "## 免责声明")
            .skip(1)
            .take_while(|line| !line.trim_start().starts_with("## "))
            .filter_map(|line| line.trim().strip_prefix("- "));

        ui::page("about-content")
            .child(div().flex_shrink_0().flex().flex_col().items_center().gap_3().py_5()
                .child(logo)
                .child(ui::heading(concat!("v", env!("CARGO_PKG_VERSION"))).text_size(px(18.)))
                .child(div().flex().items_center().gap_3()
                    .child(ui::button("github", false).label("GitHub").icon(IconName::Github)
                        .w(px(128.)).h(px(36.))
                        .on_click(cx.listener(|_, _, _, cx| Self::open_about_url(updates::REPOSITORY_URL, cx))))
                    .child(div().relative()
                        .child(ui::loading_button("check-updates", current, loading).label(label)
                            .icon(ui::refresh_icon()).w(px(128.)).h(px(36.))
                            .when(available, |button| button.primary())
                            .when(matches!(self.data.update_check, UpdateCheck::Failed), |button| button.tooltip("重试"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if matches!(this.data.update_check, UpdateCheck::Available) {
                                    Self::open_about_url(updates::RELEASES_URL, cx);
                                } else {
                                    this.data.update_check.start();
                                    cx.notify();
                                }
                            })))
                        .when(available, |button| button.child(
                            div().id("update-available-badge").test_support().absolute().top(px(-3.)).right(px(-3.))
                                .size(px(10.)).rounded_full().border_1().border_color(rgb(SURFACE))
                                .bg(rgb(ERROR)))))))
            .child(ui::card().max_w(px(560.)).flex_shrink_0()
                .child(ui::heading("免责声明"))
                .child(div().flex().flex_col().gap_2()
                    .children(disclaimer.map(|text| {
                        div().flex().gap_2().items_start()
                            .child(ui::muted("•").flex_shrink_0())
                            .child(ui::muted(text).flex_1().min_w_0())
                    }))))
    }
}
