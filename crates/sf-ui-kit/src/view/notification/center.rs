use super::*;

type CommandExecutor = std::rc::Rc<dyn Fn(CommandId, &mut Window, &mut App)>;

pub struct Center {
    _subscription: Subscription,
    execute: CommandExecutor,
    locale: crate::model::localization::Localizer,
    hovered: Option<u64>,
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
            hovered: None,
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
        let resolve = |key: &str| {
            self.locale
                .resolve(&sf_protocol::localization::MessageId::new(key))
        };
        if events.is_empty() {
            let empty_label = resolve("notification.empty");
            return div()
                .size_full()
                .min_h(gpui::px(0.0))
                .flex()
                .flex_col()
                .child(crate::view::components::empty_state(
                    crate::view::components::Icon::new(crate::view::components::IconName::Bell)
                        .size(gpui::px(16.0))
                        .color(crate::view::theme::colors(cx).text_tertiary),
                    empty_label,
                    None,
                    None,
                    cx,
                ));
        }
        let _ = self.execute.clone();
        div()
            .w_full()
            .min_w(gpui::px(0.0))
            .flex()
            .flex_col()
            .children(events.into_iter().map(|event| {
                let id = event.id;
                let time = local_time(event.occurred_at);
                let hovered = self.hovered == Some(id);
                super::notification_item(
                    id,
                    event.severity,
                    event.title.clone(),
                    event.message.clone(),
                    Some(time.into()),
                    !event.read,
                    hovered,
                    super::NotificationPlacement::List,
                    cx,
                )
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        if this.hovered != Some(id) {
                            this.hovered = Some(id);
                            cx.notify();
                        }
                    } else if this.hovered == Some(id) {
                        this.hovered = None;
                        cx.notify();
                    }
                }))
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
