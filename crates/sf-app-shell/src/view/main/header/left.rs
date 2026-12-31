use super::*;
use sf_protocol::extension_ui::ChromeRegion;

impl Shell {
    pub(super) fn render_header_left(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .gap(tokens::spacing::XS)
            .child(
                div()
                    .size(tokens::size::BUTTON_XS)
                    .rounded(tokens::radius::CONTROL)
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme::colors(cx).accent_base)
                    .text_color(theme::colors(cx).accent_on_accent)
                    .text_size(tokens::typography::FONT_XS)
                    .child("L"),
            )
            .child(self.render_top_bar_region(ChromeRegion::Start, window, cx))
    }
}
