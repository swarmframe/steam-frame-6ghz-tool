use crate::diagnostics::{self, Source as DiagnosticSource};

impl Dashboard {
    fn show_diagnostics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_headset_secrets(window, cx);
        self.modal = None;
        self.enter_diagnostics();
        cx.notify();
    }

    fn enter_diagnostics(&mut self) {
        self.page = Page::Diagnostics;
        self.data.refresh_diagnostics();
    }

    fn poll_watcher_diagnosis(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(frame) = self.frame.as_ref().filter(|frame| frame.read(cx).diagnosis_ready()) else {
            return false;
        };
        let Some(result) = frame.update(cx, |view, _| view.take_diagnosis()) else {
            return false;
        };
        self.apply_watcher_diagnosis(result);
        true
    }

    fn apply_watcher_diagnosis(&mut self, result: Result<diagnostics::WatcherResult, String>) {
        if self.page == Page::Headset {
            self.enter_diagnostics();
        }
        let diagnostics = &mut self.data.diagnostics;
        match result {
            Ok(snapshot) => {
                diagnostics.watcher = Some(snapshot);
                diagnostics.watcher_error = None;
                self.data.diagnosis_previews[DiagnosticSource::Watcher as usize] = Default::default();
            }
            Err(error) => diagnostics.watcher_error = Some(error),
        }
        if self.page == Page::Diagnostics && diagnostics.source != DiagnosticSource::Watcher {
            diagnostics.source = DiagnosticSource::Watcher;
            self.data.diagnosis_scroll.scroll_to_bottom();
        }
    }

    fn diagnostic_status(&self, source: DiagnosticSource, cx: &Context<Self>) -> String {
        match source {
            DiagnosticSource::Program => {
                let writer = match &self.data.writer_error {
                    Some(error) => format!("日志写入异常：{error}"),
                    None if self.data.program_log.is_none() => "日志写入器不可用".into(),
                    None => "日志写入器已启动".into(),
                };
                format!("版本 {} · {writer}", env!("CARGO_PKG_VERSION"))
            }
            DiagnosticSource::Receiver => {
                self.data.device_status.as_ref().map_or_else(|| {
                    format!("发现 {} 个接收器 · {}", self.data.adapters.len(), self.data.status)
                }, |status| format!("发现 {} 个接收器 · {}", self.data.adapters.len(), status_summary(status)))
            }
            DiagnosticSource::WindowsService => {
                if let Some(state) = self.data.auto_state {
                    let (label, detail) = Self::automation_status(state);
                    let mut status = if state.installed || state.needs_cleanup {
                        format!("{label} · {detail}")
                    } else {
                        "未安装 Windows 自启服务，仍可查看历史日志。".into()
                    };
                    if state.paused { status.push_str(" · 自动应用已暂停"); }
                    if !matches!(state.exit_code, 0 | ERROR_SERVICE_NEVER_STARTED) {
                        status.push_str(&format!(" · Windows 错误码 {}", state.exit_code));
                    }
                    status
                } else {
                    self.data.auto_error.clone().unwrap_or_else(|| "正在确认 Windows 自启服务状态…".into())
                }
            }
            DiagnosticSource::Headset => {
                let frame = self.frame.as_ref().map(|frame| frame.read(cx));
                if frame.is_some_and(crate::gpui_frame::FrameView::operation_pending) {
                    "正在处理头显操作…".into()
                } else {
                    frame.and_then(crate::gpui_frame::FrameView::setup_result)
                        .map_or_else(|| "头显操作历史 · 实时状态见 SteamOS 自启脚本".into(),
                            |result| format!("本次最后一次头显设置 · {}", result.message()))
                }
            }
            DiagnosticSource::Watcher => self.data.diagnostics.watcher.as_ref().map_or_else(|| {
                if self.data.diagnostics.view().history.raw.is_empty() {
                    "请先通过 SSH 连接头显。".into()
                } else {
                    "显示最近保存的本地快照。连接头显后可刷新状态和日志。".into()
                }
            }, |result| {
                let prefix = if self.data.diagnostics.watcher_error.is_some() { "上次成功读取 · " } else { "" };
                format!("{prefix}头显 {} · {}\n{}", result.target, ui_log::local_time(&result.checked_at), result.status)
            }),
        }
    }

    fn diagnostics_page(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = &self.data.diagnostics;
        let source = state.source;
        let view = state.view();
        let history = &view.history;
        let scroll = &self.data.diagnosis_scroll;
        let status = self.diagnostic_status(source, cx);
        let sources = Tabs::new("diagnostic-sources").flex().gap_1().border_b_1().border_color(rgb(BORDER))
            .children(DiagnosticSource::ALL.into_iter().enumerate().map(|(index, item)| {
                let selected = item == source;
                base::Tab::new(("diagnostic-source", index)).selected(selected)
                    .flex_grow(1.).h(px(36.)).px_2().whitespace_nowrap().text_size(px(13.)).font_semibold()
                    .cursor_pointer().rounded_t(px(6.)).border_b_2()
                    .text_color(rgb(if selected { ui::ACCENT } else { MUTED }))
                    .border_color(if selected { rgb(ui::ACCENT).into() } else { transparent_black() })
                    .when(!selected, |tab| tab.hover(|style| style.bg(rgb(INSET))))
                    .child(item.label())
                    .set_position(index + 1, DiagnosticSource::ALL.len())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.data.diagnostics.source != item {
                            this.data.diagnostics.source = item;
                            this.data.diagnosis_scroll.scroll_to_bottom();
                        }
                        this.data.diagnostics.action_error = None;
                        cx.notify();
                    }))
            }));
        let lines = if state.issues_only { &history.issues } else { &history.raw };
        // Retain an independent parsed document for each source and filter across switches.
        let preview = self.data.diagnosis_previews[source as usize][usize::from(state.issues_only)]
            .get_or_insert_with(|| crate::gpui_log::retained_text(cx, lines.iter().map(|line| {
                (line.as_str(), diagnostics::severity(line))
            })))
            .clone();
        let (summary, summary_color) = if state.refreshing() {
            ("正在读取本地日志".into(), MUTED)
        } else if history.raw.is_empty() {
            ("暂无可预览的日志".into(), MUTED)
        } else if history.errors == 0 && history.warnings == 0 {
            ("未发现错误或警告".into(), MUTED)
        } else {
            (format!("{} 条错误、{} 条警告", history.errors, history.warnings),
                if history.errors > 0 { ERROR } else { WARNING })
        };
        let opening = state.opening_directory();
        let path: SharedString = view.latest_file.as_ref()
            .map_or_else(|| "—".into(), |path| path.display().to_string().into());
        let exporting = self.data.export_receiver.is_some();
        let mut notices = Vec::new();
        if let Some(error) = &state.action_error {
            notices.push((error.as_str(), ERROR));
        }
        if source == DiagnosticSource::WindowsService
            && let Some((message, level)) = &self.data.export_notice
        {
            notices.push((message.as_str(), match level {
                Level::Error => ERROR,
                Level::Warning => WARNING,
                Level::Info => MUTED,
            }));
        }
        notices.extend(history.notes.iter().map(|note| (note.as_str(), WARNING)));
        let toolbar = div().flex().justify_between().items_center().gap_2()
            .child(ui::filter_checkbox("diagnostics-issues", "只看异常")
                .checked(state.issues_only)
                .on_change(cx.listener(|this, checked, _, cx| this.set_diagnostic_filter(*checked, cx))))
            .child(div().flex().items_center().gap_2()
                .when(source == DiagnosticSource::Receiver, |row| row.child(
                    ui::loading_button("diagnostics-refresh-receiver", self.data.receiver.is_some(), self.data.refreshing)
                        .label("刷新接收器状态").icon(ui::refresh_icon())
                        .on_click(cx.listener(|this, _, _, cx| { this.data.refresh(); cx.notify(); }))))
                .when(source == DiagnosticSource::Watcher, |row| row.child(
                    ui::button("diagnostics-connect-headset", self.data.demo).label("连接 Steam Frame")
                        .on_click(cx.listener(|this, _, window, cx| this.show_headset(window, cx)))))
                .when(source == DiagnosticSource::WindowsService, |row| row
                    .child(ui::loading_button("diagnostics-export", false, exporting)
                        .label("导出程序和服务日志").icon(IconName::FileText)
                        .on_click(cx.listener(|this, _, _, cx| { this.data.save(); cx.notify(); }))))
                .child(ui::loading_button("diagnostics-folder", view.directory.is_none(), opening)
                    .label("打开日志目录").icon(IconName::FolderOpen)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.data.diagnostics.open_directory(None);
                        cx.notify();
                    })))
                .child(ui::loading_button("refresh-diagnostics", false, state.refreshing())
                    .label("刷新本地日志").icon(ui::refresh_icon())
                    .on_click(cx.listener(|this, _, _, cx| { this.data.refresh_diagnostics(); cx.notify(); }))));
        let logs_panel = ui::card().py_3().gap_2().flex_grow(1.).flex_shrink_0()
            .child(sources)
            .child(toolbar)
            .child(div().flex().flex_col().gap_2()
                .child(div().id("diagnostic-status").test_support().flex().flex_col().gap_1()
                    .rounded(px(8.)).bg(rgb(INSET)).px_3().py_2()
                    .child(ui::label(status).line_height(px(19.)))
                    .when(source == DiagnosticSource::Watcher, |area| area
                        .when_some(state.watcher_error.as_ref(), |area, error| area
                            .child(ui::muted(error.clone()).text_color(rgb(ERROR))))))
                .child(div().flex().items_center().gap_3()
                    .child(ui::muted(summary).font_semibold().text_color(rgb(summary_color)).flex_shrink_0())
                    .when_some(notices.first(), |row, (_, color)| {
                        let messages = notices.iter().map(|(text, _)| *text).collect::<Vec<_>>().join("\n");
                        row.child(ui::status_line("diagnostic-notices", messages, *color).flex_1())
                    })
                    .child(ui::muted("最近 1,000 行，最多 256 KiB").ml_auto().flex_shrink_0())))
            .child(div().flex().items_start().gap_3().rounded(px(8.)).border_1().border_color(rgb(BORDER))
                .bg(rgb(INSET)).px_3().py(px(6.))
                .child(ui::muted("日志文件").font_semibold().line_height(px(20.)).flex_shrink_0())
                .child(div().id("diagnostic-path-text").test_support().flex_1().min_w_0()
                    .child(crate::gpui_log::text("diagnostic-log-path", [(path, Level::Info)])
                        .w_full().min_w_0().line_height(px(20.)).whitespace_normal())))
            .child(crate::gpui_log::pane("diagnostics-log-scroll", scroll, preview).min_h(px(132.)))
            .when(source != DiagnosticSource::WindowsService, |panel| panel
                .children(state.legacy_directories().iter().enumerate().map(|(index, dir)| {
                    let location = dir.clone();
                    ui::button(("diagnostic-legacy-folder", index), opening).icon(IconName::FolderOpen)
                        .label(format!("打开旧日志目录：{}", dir.display()))
                        .tooltip(dir.display().to_string())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.data.diagnostics.open_directory(Some(&location));
                            cx.notify();
                        }))
                })));
        ui::page("diagnostics-content").child(logs_panel)
    }

    fn set_diagnostic_filter(&mut self, issues_only: bool, cx: &mut Context<Self>) {
        if self.data.diagnostics.issues_only != issues_only {
            self.data.diagnostics.issues_only = issues_only;
            self.data.diagnosis_scroll.scroll_to_bottom();
            cx.notify();
        }
    }
}
