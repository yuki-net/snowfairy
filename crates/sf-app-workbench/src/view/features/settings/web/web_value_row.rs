use super::*;
use crate::view::components::{ButtonTone, TextStyle, outlined_card, text, text_button};

impl SettingsFeature {
    pub(in crate::view::features::settings) fn render_web_value_row(
        &self,
        id: &'static str,
        label: &'static str,
        value: Option<String>,
        copy: WebValueCopy,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let shown = value.clone().unwrap_or_else(|| "-".to_owned());
        let copy_value = value.clone().unwrap_or_default();
        let copyable = value.is_some();
        outlined_card(cx)
            .gap_2()
            .child(text(TextStyle::Muted, self.t(label), cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        text(TextStyle::Label, shown, cx)
                            .id(id)
                            .debug_selector(move || id.into())
                            .flex_1()
                            .min_w(px(0.0)),
                    )
                    .child(
                        text_button(
                            gpui::ElementId::Name(format!("{id}-copy").into()),
                            self.t(copy.label),
                            ButtonTone::Outlined,
                            copyable,
                            cx,
                        )
                        .debug_selector(move || format!("{id}-copy"))
                        .when(copyable, |button| {
                            button
                                .focusable()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(operation) = copy.operation.clone() {
                                        this.web_request(operation, cx);
                                    } else if !copy_value.is_empty() {
                                        let message = this.t(copy.copied_label);
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            copy_value.clone(),
                                        ));
                                        if let Some(web) = &mut this.web {
                                            web.message = message;
                                        }
                                        cx.notify();
                                    }
                                }))
                        }),
                    ),
            )
    }
}
