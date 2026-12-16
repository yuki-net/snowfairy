use super::*;

impl Shell {
    pub fn command_search_provider(
        &self,
        shortcut: impl Fn(&sf_protocol::extension_ui::CommandId) -> String,
    ) -> crate::view::command_search::CommandSearchProvider {
        crate::view::command_search::CommandSearchProvider::from_registry(
            &self.feature_registry,
            &self.locale,
            shortcut,
            |contribution| self.contribution_title(contribution),
        )
    }
    pub fn set_locale_packs(
        &mut self,
        packs: &[sf_protocol::localization::LocalePack],
        locale: &sf_protocol::localization::LocaleId,
        cx: &mut Context<Self>,
    ) {
        let _ = self.locale.replace_external(packs);
        let _ = self.locale.set_active(locale);
        self.notification_center
            .update(cx, |center, cx| center.set_locale_packs(packs, locale, cx));
        cx.notify();
    }
    pub fn request_document_close(
        &mut self,
        id: sf_protocol::ids::DocumentId,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(UiCommand::CloseDocument(id));
    }
    pub fn open_recent_workspace(
        &mut self,
        root: std::path::PathBuf,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(UiCommand::OpenRecent(root));
    }
    pub fn open_new_window(&mut self, cx: &mut Context<Self>) {
        cx.emit(UiCommand::NewWindow);
    }
    pub fn toggle_devtool_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(all(debug_assertions, not(target_family = "wasm")))]
        {
            let _ = crate::toggle_devtools(window, cx);
        }
        #[cfg(all(debug_assertions, target_family = "wasm"))]
        window.toggle_inspector(cx);
        let _ = (window, cx);
    }
    pub fn open_quick_search(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(UiCommand::QuickSearch);
    }
    pub fn dismiss(&mut self, _: &Dismiss, _: &mut Window, cx: &mut Context<Self>) {
        self.shell.command_palette_open = false;
        self.tab_context = None;
        self.shell.tool_picker = None;
        self.shell.header_menu_open = false;
        self.shell.workspace_menu_open = false;
        self.shell.settings_menu_open = false;
        self.customize_open = false;
        self.custom_shortcut_picker = None;
        cx.notify();
    }
}
