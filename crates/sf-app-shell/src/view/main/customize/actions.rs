use super::*;

impl Shell {
    /// 領域末尾のドロップ先。編集中だけ表示する。
    pub(in crate::view::main) fn render_chrome_drop_zone(
        &self,
        surface: ChromeSurface,
        region: ChromeRegion,
        before: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let before = before.map(str::to_owned);
        div()
            .id(ElementId::Name(
                format!("chrome-drop-{}-{region:?}", surface.id()).into(),
            ))
            .h(px(22.0))
            .px(px(6.0))
            .rounded(tokens::radius::CONTROL)
            .border_1()
            .border_color(theme::colors(cx).border_default)
            .flex()
            .items_center()
            .text_size(tokens::typography::FONT_XS)
            .text_color(theme::colors(cx).text_tertiary)
            .child("＋")
            .on_drop(
                cx.listener(move |this, dragged: &DraggedChromeItem, _, cx| {
                    this.drop_chrome_item(dragged, surface, region, before.as_deref(), cx);
                }),
            )
            .into_any_element()
    }

    pub(in crate::view::main) fn drop_chrome_item(
        &mut self,
        dragged: &DraggedChromeItem,
        surface: ChromeSurface,
        region: ChromeRegion,
        before: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if dragged.id == before.unwrap_or_default() {
            return;
        }
        if self
            .shell
            .chrome
            .place_slot(&dragged.id, surface, region, before)
        {
            self.customize_surface = surface;
            cx.notify();
        }
    }

    pub(in crate::view::main) fn hide_chrome_item(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.shell.chrome.set_slot_hidden(id, true) {
            cx.notify();
        }
    }

    pub(in crate::view::main) fn customize_chrome_command(
        &mut self,
        command: &sf_protocol::extension_ui::CommandId,
        cx: &mut Context<Self>,
    ) -> bool {
        match command.as_str() {
            id::COMMAND_CUSTOMIZE_CHROME => {
                let surface = self.customize_surface;
                self.open_chrome_customizer(surface, cx);
                true
            }
            id::COMMAND_CYCLE_TAB_DISPLAY => {
                self.shell.chrome.cycle_tab_display();
                cx.notify();
                true
            }
            id::COMMAND_TOGGLE_SIDEBAR_COLUMNS => {
                self.shell.chrome.toggle_sidebar_columns();
                cx.notify();
                true
            }
            _ => false,
        }
    }
}
