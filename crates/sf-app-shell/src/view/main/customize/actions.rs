use super::*;

impl Shell {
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
