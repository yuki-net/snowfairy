use super::*;

impl Render for SettingsFeature {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let handle = self.content_scroll.handle();
        let offset = handle.offset().y;
        if self.pending_scroll {
            self.pending_scroll = false;
        } else if (self.sync_page_on_scroll || offset != self.last_scroll_offset)
            && handle.bounds().size.height > px(0.0)
        {
            let pages = self.visible_pages();
            let max = crate::view::gpui_compat::max_offset(&handle).height;
            let index = if max > px(0.0) && -offset >= max - px(1.0) {
                pages.len().saturating_sub(1)
            } else {
                handle.top_item().min(pages.len().saturating_sub(1))
            };
            if let Some(page) = pages.get(index)
                && self.page != *page
            {
                self.follow_page(page);
            }
            self.sync_page_on_scroll = false;
        }
        self.last_scroll_offset = offset;
        div()
            .size_full()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(self.message.clone())
            .child(self.render_settings_content(cx))
    }
}
