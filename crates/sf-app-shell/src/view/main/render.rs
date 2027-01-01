use super::*;

impl Render for Shell {
    /// Builds the window shell and input handlers, clearing panel drop bounds for the new layout pass.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_content(window, cx)
    }
}

impl Shell {
    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
        self.customize_open = focused_view
            .as_ref()
            .is_some_and(|view| view.as_str() == id::VIEW_TOOLBAR_CUSTOMIZE);
        sf_ui_kit::focus_scope::set_focused_view(cx, focused_view);
        let now = sf_ui_kit::time::Instant::now();
        self.shell.layout.finish_due_closes(now);
        self.shell.chrome.finish(now);
        if self.shell.chrome.animating(now) {
            window.request_animation_frame();
        }
        if let Some(panel_id) = self.cinema_panel.clone() {
            if let Some(panel) = self.shell.layout.panel(&panel_id).cloned() {
                let position = self
                    .shell
                    .layout
                    .zone_for_panel(&panel_id)
                    .unwrap_or(ZonePosition::Main);
                let colors = theme::colors(cx);
                let mut exit_options = sf_ui_kit::components::ButtonOptions::new(
                    sf_ui_kit::components::ButtonSize::Md,
                );
                exit_options.variant = sf_ui_kit::components::ButtonVariant::Outline;
                exit_options.icon_only = true;
                let exit = sf_ui_kit::components::button_with(
                    "fullscreen-exit",
                    Icon::new(IconName::X)
                        .size(px(14.0))
                        .color(colors.text_primary),
                    exit_options,
                    cx,
                )
                .debug_selector(|| "fullscreen-exit".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cinema_panel = None;
                    cx.notify();
                }));
                return div()
                    .size_full()
                    .relative()
                    .flex()
                    .flex_col()
                    .bg(colors.surface_canvas)
                    .text_color(colors.text_primary)
                    .child(self.render_panel_window(position, &panel, &panel_id, cx))
                    .child(
                        div()
                            .absolute()
                            .top(tokens::spacing::SM)
                            .right(tokens::spacing::SM)
                            .child(exit),
                    )
                    .into_any_element();
            }
            self.cinema_panel = None;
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
        let resize_cursor = self
            .shell
            .resizing
            .map(|target| resize_handles::zone_axis(target).cursor())
            .or_else(|| {
                self.shell
                    .panel_resize
                    .as_ref()
                    .map(|resize| resize_handles::panel_axis(resize.boundary.axis).cursor())
            });
        let main_content = self.render_main(window, cx);
        let zone_handles = {
            let geometry = self.dock_geometry.borrow().clone();
            match geometry {
                Some(geometry) => {
                    self.render_zone_handles(&geometry, sf_ui_kit::time::Instant::now(), cx)
                }
                None => div().absolute().left_0().top_0().size_full(),
            }
        };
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
            .child(main_content)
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
            .child(zone_handles)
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
                    .bottom(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(tokens::spacing::SM)
                    .children(
                        cx.global::<sf_ui_kit::notification::Store>()
                            .popups_for(window.window_handle().window_id())
                            .into_iter()
                            .map(|event| {
                                let id = event.id;
                                let hovered = self.hovered_notification == Some(id);
                                let item = sf_ui_kit::notification::notification_item(
                                    id,
                                    event.severity,
                                    event.title.clone(),
                                    event.message.clone(),
                                    None,
                                    true,
                                    hovered,
                                    sf_ui_kit::notification::NotificationPlacement::Toast,
                                    cx,
                                )
                                .on_hover(cx.listener(
                                    move |this, hovered: &bool, _, cx| {
                                        if *hovered {
                                            if this.hovered_notification != Some(id) {
                                                this.hovered_notification = Some(id);
                                                cx.notify();
                                            }
                                        } else if this.hovered_notification == Some(id) {
                                            this.hovered_notification = None;
                                            cx.notify();
                                        }
                                    },
                                ));
                                div().w(tokens::size::TOAST_WIDTH).max_w_full().child(
                                    sf_ui_kit::components::surface(
                                        sf_ui_kit::components::SurfaceVariant::Toast,
                                        cx,
                                    )
                                    .w_full()
                                    .child(item),
                                )
                            }),
                    ),
            )
            .when_some(self.custom_shortcut_picker, |root, surface| {
                root.child(self.render_custom_shortcut_picker(surface, cx))
            })
            .when_some(self.tab_context.clone(), |root, context| {
                root.child(self.render_tab_context(context, cx))
            })
            .when_some(self.panel_context.clone(), |root, context| {
                root.child(self.render_panel_context(context, cx))
            })
            .when_some(self.chrome_context_menu, |root, (surface, anchor)| {
                root.child(self.render_chrome_context_menu(surface, anchor, cx))
            })
            .when(self.shell.command_palette_open, |root| {
                root.child(self.render_command_palette(cx))
            })
            .when_some(self.shell.tool_picker.clone(), |root, target| {
                root.child(self.render_tool_picker(target, cx))
            })
            .children(self.render_status_overlays(window, cx))
            .when_some(resize_cursor, |root, cursor| root.cursor(cursor))
            .into_any_element()
    }
}
