use super::*;

impl Render for Shell {
    /// Builds the window shell and input handlers, clearing panel drop bounds for the new layout pass.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_content(window, cx)
    }
}

impl Shell {
    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused_view = {
            let state = &self.shell;
            state
                .focused_panel
                .as_ref()
                .and_then(|panel_id| state.layout.panel(panel_id))
                .and_then(|panel| state.visible_active(panel))
                .and_then(PanelTab::view_id)
                .cloned()
        };
        sf_ui_kit::focus_scope::set_focused_view(cx, focused_view);
        let now = sf_ui_kit::time::Instant::now();
        self.shell.layout.finish_due_closes(now);
        self.shell.chrome.finish(now);
        if self.shell.chrome.animating(now) {
            window.request_animation_frame();
        }
        self.zone_panel_bounds.borrow_mut().clear();
        self.panel_bounds.borrow_mut().clear();
        self.zone_bounds.borrow_mut().clear();
        self.tab_bounds.borrow_mut().clear();
        let top_height = self.shell.chrome.top_height(now);
        let bottom_height = self.shell.chrome.bottom_height(now);
        let top_mounted = self.shell.chrome.top_mounted(now);
        let bottom_mounted = self.shell.chrome.bottom_mounted(now);
        let controls_visible = self.shell.chrome.top_bar_visible();
        let controls_opacity = self.shell.chrome.controls_opacity(now, controls_visible);
        let controls_mounted = self.shell.chrome.controls_mounted(now, controls_visible);
        let full_top = crate::state::chrome::ChromeState::full_top_height();
        let full_bottom = self.shell.chrome.layout().bottom_bar_height;
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme::colors(cx).surface_canvas)
            .text_color(theme::colors(cx).text_primary)
            .track_focus(&self.focus_handle(cx))
            .key_context("Shell")
            .on_action(cx.listener(|this, action: &InvokeCommand, window, cx| {
                this.execute_command(action.0.clone().into(), window, cx);
            }))
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(Self::save_as))
            .on_action(cx.listener(Self::new_document))
            .on_action(cx.listener(Self::show_commands))
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(Self::toggle_bottom_zone))
            .on_action(cx.listener(Self::toggle_left_zone))
            .on_action(cx.listener(Self::toggle_right_zone))
            .on_key_down(cx.listener(Self::tool_picker_key_down))
            .on_key_down(cx.listener(Self::settings_menu_key_down))
            .on_key_down(cx.listener(Self::header_menu_key_down))
            .on_key_down(cx.listener(Self::workspace_menu_key_down))
            .on_mouse_move(cx.listener(Self::resize_panels))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.stop_resize(cx)),
            )
            .child(self.tab_drag_events(cx))
            .when(top_mounted, |root| {
                root.child(
                    div()
                        .h(px(top_height))
                        .w_full()
                        .flex_shrink_0()
                        .overflow_hidden()
                        .child(
                            div()
                                .mt(px(top_height - full_top))
                                .child(self.render_header(window, cx)),
                        ),
                )
            })
            .child(self.render_main(window, cx))
            .when(bottom_mounted, |root| {
                root.child(
                    div()
                        .h(px(bottom_height))
                        .w_full()
                        .flex_shrink_0()
                        .overflow_hidden()
                        .child(self.render_footer(full_bottom, cx)),
                )
            })
            .child(crate::view::chrome::window_controls_overlay(
                cx.listener(|_, _, _, cx| cx.emit(UiCommand::CloseWindow)),
                controls_visible,
                controls_opacity,
                controls_mounted,
                cx.listener(|this, hovered: &bool, _, cx| {
                    this.shell.chrome.set_controls_hovered(*hovered);
                    cx.notify();
                }),
                cx,
            ))
            .child(
                div()
                    .absolute()
                    .right(px(16.0))
                    .bottom(px(32.0))
                    .flex()
                    .flex_col()
                    .gap(tokens::spacing::SM)
                    .children(
                        cx.global::<sf_ui_kit::notification::Store>()
                            .popups_for(window.window_handle().window_id())
                            .into_iter()
                            .map(|event| {
                                let id = event.id;
                                let icon = match event.severity {
                                    sf_ui_kit::notification::Severity::Info => IconName::Info,
                                    sf_ui_kit::notification::Severity::Warning => {
                                        IconName::CircleAlert
                                    }
                                    sf_ui_kit::notification::Severity::Error => IconName::Problems,
                                };
                                let colors = theme::colors(cx);
                                div()
                                    .w(tokens::size::TOAST_WIDTH)
                                    .max_w_full()
                                    .p(tokens::spacing::MD)
                                    .rounded(tokens::radius::MENU)
                                    .border_1()
                                    .border_color(colors.border_floating)
                                    .bg(colors.surface_floating)
                                    .text_color(colors.text_primary)
                                    .flex()
                                    .items_start()
                                    .gap(tokens::spacing::SM)
                                    .child(
                                        div()
                                            .mt(px(2.0))
                                            .flex_shrink_0()
                                            .text_color(colors.text_secondary)
                                            .child(Icon::new(icon).size(tokens::size::ICON_MD)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .min_w(px(0.0))
                                            .flex_1()
                                            .flex_col()
                                            .gap(tokens::spacing::XS)
                                            .child(
                                                div()
                                                    .text_size(tokens::typography::FONT_MENU)
                                                    .line_height(
                                                        tokens::typography::LINE_HEIGHT_MENU,
                                                    )
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .child(event.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(tokens::typography::FONT_MENU)
                                                    .line_height(
                                                        tokens::typography::LINE_HEIGHT_MENU,
                                                    )
                                                    .text_color(colors.text_secondary)
                                                    .child(event.message.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id(("notification-popup-dismiss", id))
                                            .size(px(14.0))
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded_full()
                                            .border_1()
                                            .border_color(colors.border_default)
                                            .bg(colors.surface_raised)
                                            .cursor_pointer()
                                            .text_size(tokens::typography::FONT_XS)
                                            .text_color(colors.text_secondary)
                                            .hover(move |style| {
                                                style
                                                    .border_color(colors.status_danger_text)
                                                    .text_color(colors.status_danger_text)
                                            })
                                            .child("×")
                                            .on_click(cx.listener(move |_, _, _, cx| {
                                                cx.global_mut::<sf_ui_kit::notification::Store>()
                                                    .dismiss_popup(id)
                                            })),
                                    )
                            }),
                    ),
            )
            .when(self.customize_open, |root| {
                root.child(self.render_chrome_customizer(cx))
            })
            .when_some(self.custom_shortcut_picker, |root, surface| {
                root.child(self.render_custom_shortcut_picker(surface, cx))
            })
            .when_some(self.tab_context.clone(), |root, context| {
                root.child(self.render_tab_context(context, cx))
            })
            .when(self.shell.command_palette_open, |root| {
                root.child(self.render_command_palette(cx))
            })
            .when_some(self.shell.tool_picker.clone(), |root, target| {
                root.child(self.render_tool_picker(target, cx))
            })
    }
}
