use super::*;

impl Render for DesktopRoot {
    /// Renders the root shell with application quit and command-search keyboard handlers.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = {
            let session = &self.shell.read(cx).session;
            sf_app_core::state::window_title(
                Some(session.workspace_name.as_str()),
                session.workspace_id.as_deref(),
            )
        };
        if self.window_title.as_deref() != Some(title.as_str()) {
            window.set_window_title(&title);
            self.window_title = Some(title);
        }
        div()
            .size_full()
            .relative()
            .on_action(cx.listener(|root, _: &crate::view::app::Quit, window, cx| {
                cx.stop_propagation();
                root.close_application(window, cx);
            }))
            .on_modifiers_changed(cx.listener(
                |root, event: &gpui::ModifiersChangedEvent, window, cx| {
                    if root
                        .double_shift
                        .modifiers_changed(event.modifiers, crate::view::time::Instant::now())
                    {
                        root.command(UiCommand::QuickSearch, window, cx);
                    }
                },
            ))
            .on_key_down(cx.listener(|root, event: &gpui::KeyDownEvent, _, cx| {
                let keys = &event.keystroke;
                if keys.modifiers.alt
                    && !keys.modifiers.control
                    && !keys.modifiers.platform
                    && !keys.modifiers.shift
                    && keys.key.eq_ignore_ascii_case("p")
                {
                    root.editor
                        .update(cx, |editor, cx| editor.toggle_markdown_split(cx));
                    cx.stop_propagation();
                    return;
                }
                if keys.key != "shift" {
                    root.double_shift.normal_key_pressed();
                }
            }))
            .child(self.shell.clone())
            .children(self.update.clone())
            .children(self.v2_panels.read(cx).dialog())
            .children(
                self.keymap
                    .update(cx, |keymap, cx| keymap.render_dialog(window, cx)),
            )
            .children(
                self.settings
                    .update(cx, |settings, cx| settings.render_web_dialog(cx)),
            )
            .when(self.universal_search_open, |root| {
                root.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .justify_center()
                        .items_start()
                        .pt(gpui::px(72.))
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.close_universal_search(window, cx);
                            }),
                        )
                        .child(
                            crate::view::components::floating_panel(
                                "universal-search",
                                crate::view::components::SurfaceVariant::Popover,
                                cx,
                            )
                            .debug_selector(|| "universal-search-popup".into())
                            .w(gpui::relative(0.9))
                            .max_w(gpui::px(620.))
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .child(self.universal_search.clone()),
                        ),
                )
            })
    }
}
