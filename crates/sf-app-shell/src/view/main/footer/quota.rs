use super::*;
use sf_ui_kit::components::{Popup, PopupPlacement, PopupScope};
use sf_ui_kit::quota;

impl Shell {
    pub(super) fn render_quota_widget(&self, cx: &mut Context<Self>) -> AnyElement {
        let providers = quota::current_quota_providers(cx);
        let mut row = div().flex().items_center().gap(tokens::spacing::XS);
        for provider in providers {
            let id = provider.id;
            let active = self.quota_open == Some(id);
            let chip = quota::quota_chip(&provider, active, cx)
                .debug_selector(move || format!("quota-chip-{}", id.as_str()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.quota_open = if this.quota_open == Some(id) {
                        None
                    } else {
                        Some(id)
                    };
                    cx.notify();
                }));
            let on_details = cx.listener(|this, _, _, cx| {
                this.quota_open = None;
                this.open_quota_view(cx);
            });
            let popup = Popup::new(chip, PopupPlacement::AboveEnd, PopupScope::default())
                .offset_y(px(-4.0))
                .on_dismiss(cx.listener(move |this, _: &(), _, cx| {
                    if this.quota_open == Some(id) {
                        this.quota_open = None;
                        cx.notify();
                    }
                }))
                .when(active, |popup| {
                    popup.content(
                        sf_ui_kit::components::floating_panel(
                            ElementId::Name(format!("quota-popover-{}", id.as_str()).into()),
                            sf_ui_kit::components::SurfaceVariant::Popover,
                            cx,
                        )
                        .p(tokens::spacing::XS)
                        .child(quota::quota_popover(
                            &provider,
                            &self.locale,
                            on_details,
                            cx,
                        )),
                    )
                });
            row = row.child(popup);
        }
        row.into_any_element()
    }
}
