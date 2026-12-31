use crate::state::PointerPosition;
use crate::view::main::*;

impl Shell {
    pub fn open_tool_picker(
        &mut self,
        panel_id: crate::PanelId,
        anchor: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shell.layout.panel(&panel_id).is_none() {
            return;
        }
        self.shell.focused_panel = Some(panel_id.clone());
        let target = PickerTarget::Panel(panel_id);
        self.shell.tool_picker_anchor = self.tool_picker_anchor_for(&target, anchor);
        self.shell.tool_picker = Some(target);
        self.shell.set_tool_picker_query(String::new());
        sf_ui_kit::gpui_compat::focus(window, &self.focus_handle, cx);
        cx.notify();
    }

    fn tool_picker_anchor_for(
        &self,
        target: &PickerTarget,
        fallback: gpui::Point<gpui::Pixels>,
    ) -> PointerPosition {
        if let Some(bounds) = self
            .tool_picker_trigger_bounds
            .borrow()
            .get(&target.trigger_key())
        {
            return PointerPosition::new(
                bounds.origin.x.into(),
                (bounds.origin.y + bounds.size.height).into(),
            );
        }
        PointerPosition::new(fallback.x.into(), fallback.y.into())
    }

    pub(in crate::view::main) fn open_empty_zone_picker(
        &mut self,
        position: ZonePosition,
        anchor: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.shell.layout.zone_open(position) || self.shell.layout.zone_has_panels(position) {
            return;
        }
        let target = PickerTarget::Zone(position);
        self.shell.tool_picker_anchor = self.tool_picker_anchor_for(&target, anchor);
        self.shell.tool_picker = Some(target);
        self.shell.set_tool_picker_query(String::new());
        sf_ui_kit::gpui_compat::focus(window, &self.focus_handle, cx);
        cx.notify();
    }

    pub fn close_settings_menu(&mut self, cx: &mut Context<Self>) {
        if self.shell.settings_menu_open {
            self.shell.settings_menu_open = false;
            cx.notify();
        }
    }

    pub fn settings_menu_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shell.settings_menu_open && event.keystroke.key == "escape" {
            self.close_settings_menu(cx);
        }
    }

    pub fn open_settings_view(&mut self, cx: &mut Context<Self>) {
        self.open_view_in_zone(ZonePosition::Main, ViewId::new(id::VIEW_SETTINGS), cx);
        self.shell.focused_panel = self
            .shell
            .layout
            .find_tab(&PanelTab::tool(ViewId::new(id::VIEW_SETTINGS)));
        self.shell.settings_menu_open = false;
        self.refresh_feature_activation(cx);
        cx.notify();
    }

    pub fn open_extensions_view(&mut self, cx: &mut Context<Self>) {
        self.open_view_in_zone(ZonePosition::Main, ViewId::new(id::VIEW_EXTENSIONS), cx);
        self.shell.focused_panel = self
            .shell
            .layout
            .find_tab(&PanelTab::tool(ViewId::new(id::VIEW_EXTENSIONS)));
        self.shell.settings_menu_open = false;
        self.refresh_feature_activation(cx);
        cx.notify();
    }

    pub fn open_keymap_view(&mut self, cx: &mut Context<Self>) {
        self.open_view_in_zone(ZonePosition::Main, ViewId::new(id::VIEW_KEYMAP), cx);
        self.shell.focused_panel = self
            .shell
            .layout
            .find_tab(&PanelTab::tool(ViewId::new(id::VIEW_KEYMAP)));
        self.shell.settings_menu_open = false;
        self.refresh_feature_activation(cx);
        cx.notify();
    }

    pub fn open_quota_view(&mut self, cx: &mut Context<Self>) {
        self.open_view_in_zone(ZonePosition::Main, ViewId::new(id::VIEW_QUOTA), cx);
        self.shell.focused_panel = self
            .shell
            .layout
            .find_tab(&PanelTab::tool(ViewId::new(id::VIEW_QUOTA)));
        self.refresh_feature_activation(cx);
        cx.notify();
    }

    pub fn select_tab_in_panel(
        &mut self,
        panel_id: PanelId,
        position: ZonePosition,
        tab: PanelTab,
        cx: &mut Context<Self>,
    ) {
        self.shell.layout.set_panel_open(&panel_id, true);
        self.request_zone_open(position, true, cx);
        self.shell.open_panel_tab(&panel_id, tab);
        self.refresh_feature_activation(cx);
        cx.notify();
    }

    pub fn close_tab_in_panel(
        &mut self,
        _panel: PanelId,
        _position: ZonePosition,
        tab: PanelTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab_mutations_blocked || self.shell.layout.tab_is_pinned(&tab) {
            return;
        }
        let PanelTab::Document(document_id) = tab else {
            if self.tool_close_requires_confirmation(&tab, cx) {
                let answer = window.prompt(
                    gpui::PromptLevel::Warning,
                    &self.t("tab.close-resource.title"),
                    Some(&self.t("tab.close-resource.message")),
                    &[
                        gpui::PromptButton::new(self.t("tab.close-resource.confirm")),
                        gpui::PromptButton::cancel(self.t("tab.close-resource.cancel")),
                    ],
                    cx,
                );
                cx.spawn(async move |this, cx| {
                    if matches!(answer.await, Ok(0)) {
                        let _ = this.update(cx, |this, cx| {
                            if this.tab_mutations_blocked || this.shell.layout.tab_is_pinned(&tab) {
                                return;
                            }
                            if let Some(panel_id) = this.shell.layout.panel_for_tab(&tab) {
                                this.close_tool_tab(&panel_id, &tab, cx);
                                this.refresh_feature_activation(cx);
                                cx.notify();
                            }
                        });
                    }
                })
                .detach();
                return;
            }
            if let Some(panel_id) = self.shell.layout.panel_for_tab(&tab) {
                self.close_tool_tab(&panel_id, &tab, cx);
            }
            self.refresh_feature_activation(cx);
            cx.notify();
            return;
        };

        self.request_document_close(document_id, window, cx);
    }

    pub fn set_tab_mutations_blocked(&mut self, blocked: bool, cx: &mut Context<Self>) {
        self.tab_mutations_blocked = blocked;
        if blocked {
            self.tab_context = None;
        }
        cx.notify();
    }

    /// タブを1つ閉じる。閉じたタブの個体を所有する機能へ終了を伝える。
    ///
    /// Resource を持つタブは、その個体だけの Resource を終了する。他のタブの
    /// Resource には触れない。Hydration（表示の付け替え）は Layout の責務。
    pub fn close_tool_tab(&mut self, panel_id: &PanelId, tab: &PanelTab, cx: &mut Context<Self>) {
        if let Some(view) = tab.view_id() {
            self.feature_registry
                .deactivate_instance(view, &tab.instance_id(), cx);
        }
        self.shell
            .layout
            .remove_tab(panel_id, tab, sf_ui_kit::time::Instant::now());
        self.schedule_empty_close(panel_id.clone(), cx);
        self.feature_registry
            .close_view_instance(&tab.instance_id());
    }

    /// タブをまとめて閉じた後に呼ぶ。`tabs` は実際に閉じたタブだけが渡される。
    ///
    /// この経路はタブの Close 操作だけが使う（Window 終了は `close_tools` を
    /// 空のまま渡す）。Resource を持つタブが消えたときだけ、個体所有者へ終了を伝える。
    pub fn close_tools_after_batch(&mut self, tabs: &[PanelTab], cx: &mut Context<Self>) {
        for tab in tabs {
            if !matches!(tab, PanelTab::Tool { .. }) || self.shell.layout.tab_is_pinned(tab) {
                continue;
            }
            let Some(panel_id) = self.shell.layout.panel_for_tab(tab) else {
                continue;
            };
            self.close_tool_tab(&panel_id, tab, cx);
        }
        self.refresh_feature_activation(cx);
        cx.notify();
    }

    pub fn toggle_panel_controls(&mut self, cx: &mut Context<Self>) {
        self.shell.show_panel_controls = !self.shell.show_panel_controls;
        cx.notify();
    }

    pub fn close_tool_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shell.tool_picker.take().is_some() {
            self.shell.set_tool_picker_query(String::new());
            sf_ui_kit::gpui_compat::focus(window, &self.focus_handle, cx);
            cx.notify();
        }
    }

    pub fn select_tool_from_picker(
        &mut self,
        target: PickerTarget,
        view: ViewId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(position) = self.picker_position(&target) else {
            self.close_tool_picker(window, cx);
            return;
        };
        let Some(instance_policy) = self
            .feature_registry
            .tool_contributions(position)
            .into_iter()
            .find(|contribution| contribution.view.as_ref() == Some(&view))
            .map(|contribution| contribution.instance_policy)
        else {
            return;
        };
        // 宣言に従ってタブを作る。個体化する View は新しい個体、外部 Resource を
        // 参照する View は Resource 未確定の新しいタブになる。
        let tab = match instance_policy {
            sf_protocol::extension_ui::ToolInstancePolicy::Shared => {
                self.shared_tab_for_view(&view)
            }
            sf_protocol::extension_ui::ToolInstancePolicy::Multiple => {
                let Ok(instance) = self.shell.next_tool_instance(&view) else {
                    return;
                };
                self.new_tab_for(&view, instance, None)
            }
        };
        if !self
            .feature_registry
            .can_create_view(&view, instance_policy)
        {
            return;
        }
        let opened = match target {
            PickerTarget::Panel(panel_id) => self.shell.open_panel_tab(&panel_id, tab),
            PickerTarget::Zone(position) => self
                .shell
                .layout
                .move_tab_to_zone(position, tab, sf_ui_kit::time::Instant::now())
                .map(|id| {
                    self.shell.focused_panel = Some(id);
                })
                .is_ok(),
        };
        if !opened {
            return;
        }
        self.synchronize_view_instances(cx);
        self.shell.tool_picker = None;
        self.shell.set_tool_picker_query(String::new());
        sf_ui_kit::gpui_compat::focus(window, &self.focus_handle, cx);
        self.refresh_feature_activation(cx);
        cx.notify();
    }
}
