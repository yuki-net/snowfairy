use super::*;

type CommandExecutor = std::rc::Rc<dyn Fn(CommandId, &mut Window, &mut App)>;

pub struct Center {
    _subscription: Subscription,
    execute: CommandExecutor,
    locale: crate::model::localization::Localizer,
}

impl Center {
    pub fn set_locale_packs(
        &mut self,
        packs: &[sf_protocol::localization::LocalePack],
        locale: &sf_protocol::localization::LocaleId,
        cx: &mut GpuiContext<Self>,
    ) {
        let _ = self.locale.replace_external(packs);
        let _ = self.locale.set_active(locale);
        cx.notify();
    }
    pub fn new(execute: CommandExecutor, cx: &mut GpuiContext<Self>) -> Self {
        cx.default_global::<Store>();
        Self {
            _subscription: cx.observe_global::<Store>(|_, cx| cx.notify()),
            execute,
            locale: crate::model::localization::Localizer::bundled(),
        }
    }

    pub fn set_locale(
        &mut self,
        locale: &sf_protocol::localization::LocaleId,
        cx: &mut GpuiContext<Self>,
    ) {
        self.locale.set_active(locale);
        cx.notify();
    }
}

impl Render for Center {
    fn render(&mut self, _: &mut Window, cx: &mut GpuiContext<Self>) -> impl IntoElement {
        let events = cx
            .global::<Store>()
            .events()
            .iter()
            .rev()
            .cloned()
            .collect::<Vec<_>>();
        let execute = self.execute.clone();
        let empty = events.is_empty();
        let resolve = |key: &str| {
            self.locale
                .resolve(&sf_protocol::localization::MessageId::new(key))
        };
        let empty_label = resolve("notification.empty");
        let mark_read = resolve("notification.mark-read");
        let mark_unread = resolve("notification.mark-unread");
        let delete = resolve("notification.delete");
        let colors = crate::view::theme::colors(cx);
        if empty {
            return div()
                .size_full()
                .min_h(gpui::px(0.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h(gpui::px(0.0))
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(gpui::px(4.0))
                        .text_center()
                        .child(
                            div().text_color(colors.text_tertiary).child(
                                crate::view::components::Icon::new(
                                    crate::view::components::IconName::Bell,
                                )
                                .size(gpui::px(16.0)),
                            ),
                        )
                        .child(
                            div()
                                .text_size(gpui::px(10.0))
                                .text_color(colors.text_secondary)
                                .child(empty_label),
                        ),
                );
        }
        div()
            .w_full()
            .min_w(gpui::px(0.0))
            .flex()
            .flex_col()
            .children(events.into_iter().map(|event| {
                let id = event.id;
                let time = local_time(event.occurred_at);
                let _severity = event.severity.label(&self.locale);
                let severity_icon = match event.severity {
                    Severity::Info => crate::view::components::IconName::Info,
                    Severity::Warning => crate::view::components::IconName::CircleAlert,
                    Severity::Error => crate::view::components::IconName::Problems,
                };
                let title_and_message = div()
                    .flex()
                    .min_w(gpui::px(0.0))
                    .flex_1()
                    .flex_col()
                    .gap(gpui::px(4.0))
                    .child(
                        div()
                            .flex()
                            .min_w(gpui::px(0.0))
                            .items_start()
                            .gap(gpui::px(8.0))
                            .child(
                                div()
                                    .min_w(gpui::px(0.0))
                                    .flex_1()
                                    .text_size(gpui::px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(colors.text_primary)
                                    .child(event.title.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .h(gpui::px(18.0))
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_end()
                                    .gap(gpui::px(6.0))
                                    .when(!event.read, |meta| {
                                        meta.child(
                                            div()
                                                .size(gpui::px(6.0))
                                                .rounded_full()
                                                .bg(colors.accent_base),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_size(gpui::px(12.0))
                                            .text_color(colors.text_tertiary)
                                            .child(time),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(gpui::px(13.0))
                            .text_color(colors.text_secondary)
                            .child(event.message.clone()),
                    )
                    .children(
                        event
                            .actions
                            .into_iter()
                            .enumerate()
                            .map(|(index, action)| {
                                let execute = execute.clone();
                                div()
                                    .id(gpui::SharedString::from(format!(
                                        "notification-action-{id}-{index}"
                                    )))
                                    .cursor_pointer()
                                    .text_color(colors.accent_text)
                                    .child(action.label)
                                    .on_click(move |_, window, cx| {
                                        execute(action.command.clone(), window, cx)
                                    })
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(gpui::px(8.0))
                            .text_size(gpui::px(11.0))
                            .text_color(colors.text_tertiary)
                            .child(
                                div()
                                    .id(("notification-read", id))
                                    .cursor_pointer()
                                    .hover(move |style| style.text_color(colors.text_primary))
                                    .child(if event.read {
                                        mark_unread.clone()
                                    } else {
                                        mark_read.clone()
                                    })
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.global_mut::<Store>().set_read(id, !event.read);
                                    })),
                            )
                            .child(
                                div()
                                    .id(("notification-delete", id))
                                    .cursor_pointer()
                                    .hover(move |style| style.text_color(colors.text_primary))
                                    .child(delete.clone())
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.global_mut::<Store>().delete(id);
                                    })),
                            ),
                    );
                div()
                    .id(("notification-row", id))
                    .debug_selector(move || format!("notification-row-{id}"))
                    .flex()
                    .min_w(gpui::px(0.0))
                    .items_start()
                    .gap(gpui::px(8.0))
                    .rounded(gpui::px(8.0))
                    .px(gpui::px(8.0))
                    .py(gpui::px(8.0))
                    .cursor_pointer()
                    .hover(move |style| style.bg(colors.surface_raised))
                    .child(
                        div()
                            .mt(gpui::px(2.0))
                            .flex_shrink_0()
                            .text_color(colors.text_secondary)
                            .child(
                                crate::view::components::Icon::new(severity_icon)
                                    .size(gpui::px(16.0)),
                            ),
                    )
                    .child(title_and_message)
                    .when(!event.read, |row| {
                        row.child(div().debug_selector(move || format!("notification-unread-{id}")))
                    })
            }))
    }
}

pub(super) fn local_time(time: SystemTime) -> String {
    let millis = time
        .duration_since(web_time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default();
    let local = chrono::DateTime::from_timestamp_millis(millis)
        .unwrap_or_default()
        .with_timezone(&chrono::Local);
    local.format("%H:%M").to_string()
}
