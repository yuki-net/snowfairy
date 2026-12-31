use super::*;
use sf_protocol::extension_ui::ChromeRegion;

impl Shell {
    pub(super) fn render_header_right(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .h_full()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .justify_end()
            .gap_1()
            .child(self.render_top_bar_region(ChromeRegion::End, window, cx))
    }
}
