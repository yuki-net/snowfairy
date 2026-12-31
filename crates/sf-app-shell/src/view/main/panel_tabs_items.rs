use super::*;

/// アイコンのみ表示でもタブ名を確認できるようにするホバー表示。
struct TabLabelTooltip {
    label: String,
}

impl Render for TabLabelTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        sf_ui_kit::components::floating_panel("tab-label-tooltip", SurfaceVariant::Popover, cx)
            .px_2()
            .py_1()
            .text_size(tokens::typography::FONT_SM)
            .child(self.label.clone())
    }
}

pub(super) struct TabRender<'a> {
    pub(super) position: ZonePosition,
    pub(super) panel: &'a PanelHost,
    pub(super) panel_id: &'a PanelId,
    pub(super) index: usize,
    pub(super) tab: &'a PanelTab,
    pub(super) is_panel_focused: bool,
    pub(super) two_columns: bool,
    pub(super) sidebar_surface: Option<sf_protocol::extension_ui::ChromeSurface>,
}

impl Shell {
    pub(super) fn render_tab_item(
        &self,
        render: TabRender<'_>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let TabRender {
            position,
            panel,
            panel_id,
            index,
            tab,
            is_panel_focused,
            two_columns,
            sidebar_surface,
        } = render;
        let label = self.tab_title(position, tab);
        let active = self.shell.visible_active(panel) == Some(tab);
        let file_icon = match tab {
            PanelTab::Document(document_id) => self
                .session
                .tabs()
                .into_iter()
                .find(|document| document.id == *document_id)
                .map(|document| {
                    crate::model::file_display::display_info(
                        document
                            .path
                            .as_deref()
                            .unwrap_or_else(|| std::path::Path::new("")),
                        FileEntryKind::File,
                        &self.languages,
                    )
                    .icon
                }),
            PanelTab::Tool { .. } => None,
        };
        let tool_icon = tab.view_id().and_then(|view| {
            self.feature_registry
                .zone_contributions(position)
                .into_iter()
                .find(|contribution| contribution.view.as_ref() == Some(view))
                .map(|contribution| IconName::for_tool(contribution.icon.as_str()))
        });
        let tab_display = self.shell.chrome.tab_display();
        let has_icon = file_icon.is_some() || tool_icon.is_some();
        let show_icon = if two_columns {
            true
        } else {
            tab_display.shows_icon()
        };
        let show_label = if two_columns {
            !has_icon
        } else {
            tab_display.shows_label(sidebar_surface.is_some()) || !has_icon
        };
        let file_icon = show_icon.then_some(file_icon).flatten();
        let tool_icon = show_icon.then_some(tool_icon).flatten();
        let tooltip_label = label.clone();
        let tab = tab.clone();
        let close_tab = tab.clone();
        let context_tab = tab.clone();
        let context_panel = panel_id.clone();
        let pinned = panel.pinned.contains(&tab);
        let debug_id = format!("panel-tab-{}-{index}", panel_id.as_str());
        let select_panel = panel_id.clone();
        let close_panel_id = panel_id.clone();
        let drag_shell = cx.entity().downgrade();
        let drag_label = label.clone();
        let measured = std::rc::Rc::new(std::cell::Cell::new(None::<gpui::Bounds<Pixels>>));
        let measure_bounds = measured.clone();
        let tab_bounds = self.tab_bounds.clone();
        let measured_tab = tab.clone();
        let drag = DraggedPanelTab {
            group: self.group,
            source_host: self.host,
            source_panel: panel_id.clone(),
            tab: tab.clone(),
        };

        let (bg_color, border_color, text_color) = if active && is_panel_focused {
            (
                theme::colors(cx).accent_subtle,
                theme::colors(cx).accent_base,
                theme::colors(cx).text_primary,
            )
        } else if active {
            (
                theme::colors(cx).selection_row,
                theme::colors(cx).border_default,
                theme::colors(cx).text_primary,
            )
        } else {
            (
                gpui::rgba(0x00000000),
                gpui::rgba(0x00000000),
                theme::colors(cx).text_secondary,
            )
        };

        div()
            .id(ElementId::Name(
                format!("panel-tab-{}-{index}", panel_id.as_str()).into(),
            ))
            .debug_selector(move || debug_id.clone())
            .h(px(if two_columns { 22.0 } else { 26.0 }))
            .when(two_columns, |tab_el| tab_el.w(px(24.0)).justify_center())
            .relative()
            .child(
                gpui::canvas(
                    move |bounds, _, _| {
                        measure_bounds.set(Some(bounds));
                        tab_bounds.borrow_mut().insert(measured_tab.clone(), bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .px(px(4.0))
            .gap(tokens::size::TAB_GAP)
            .rounded(tokens::radius::CONTROL)
            .border_1()
            .border_color(border_color)
            .bg(bg_color)
            .flex()
            .items_center()
            .text_size(tokens::typography::FONT_SM)
            .line_height(tokens::typography::LINE_HEIGHT_SM)
            .text_color(text_color)
            .hover(|style| {
                if !active {
                    style
                        .bg(theme::colors(cx).surface_hover)
                        .text_color(theme::colors(cx).text_primary)
                } else {
                    style
                }
            })
            .cursor(CursorStyle::PointingHand)
            .on_drag(drag, move |drag: &DraggedPanelTab, offset, window, cx| {
                let size = measured
                    .get()
                    .map(|bounds| bounds.size)
                    .unwrap_or(gpui::size(px(160.), px(26.)));
                let preview = crate::view::drag_preview::open(
                    &drag_label,
                    file_icon,
                    pinned,
                    size,
                    window.mouse_position(),
                    window,
                    cx,
                );
                let _ = drag_shell.update(cx, |shell, _| {
                    shell.drop_target = None;
                    shell.tab_drag.begin(drag.clone());
                    shell.drag_preview = preview;
                });
                cx.new(|_| {
                    crate::view::drag_preview::DragPreview::new(
                        drag_label.clone(),
                        file_icon,
                        pinned,
                        size,
                        point(offset.x - size.width / 2., offset.y - size.height / 2.),
                        !cfg!(target_os = "windows"),
                    )
                })
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if this.tab_mutations_blocked {
                        return;
                    }
                    this.tab_context =
                        Some((context_panel.clone(), context_tab.clone(), event.position));
                    sf_ui_kit::gpui_compat::focus(window, &this.focus_handle, cx);
                    cx.notify();
                }),
            )
            .on_click(cx.listener(move |this, _, window, cx| match tab.clone() {
                PanelTab::Tool { view, .. } => {
                    this.select_tab_in_panel(select_panel.clone(), position, tab.clone(), cx);
                    // 外部 Resource を参照するタブは、その Resource を操作対象にする。
                    if let Some(resource) = tab.resource() {
                        cx.emit(UiCommand::ActivateViewResource {
                            view,
                            resource: resource.to_owned(),
                        });
                    }
                }
                PanelTab::Document(document_id) => {
                    this.select_tab_in_panel(
                        select_panel.clone(),
                        position,
                        PanelTab::Document(document_id.clone()),
                        cx,
                    );
                    cx.emit(UiCommand::ActivateDocument(document_id));
                    let _ = window;
                }
            }))
            .when_some(file_icon, |tab_el, icon| {
                tab_el.child(sf_ui_kit::components::FileIcon::new(icon).size(px(12.0)))
            })
            .when_some(tool_icon, |tab_el, icon| {
                tab_el.child(Icon::new(icon).size(px(12.0)).color(text_color))
            })
            .when(!show_label, |tab_el| {
                tab_el.tooltip(move |_, cx| {
                    cx.new(|_| TabLabelTooltip {
                        label: tooltip_label.clone(),
                    })
                    .into()
                })
            })
            .when(show_label, |tab_el| tab_el.child(label))
            .when(!pinned && !two_columns, |element| {
                element.child(
                    div()
                        .id(ElementId::Name(
                            format!("close-tab-{}-{index}", panel_id.as_str()).into(),
                        ))
                        .size(px(16.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(tokens::radius::CONTROL)
                        .text_color(theme::colors(cx).text_secondary)
                        .cursor(CursorStyle::PointingHand)
                        .hover(|style| style.text_color(theme::colors(cx).text_primary))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| {
                                cx.stop_propagation();
                            }),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_tab_in_panel(
                                close_panel_id.clone(),
                                position,
                                close_tab.clone(),
                                window,
                                cx,
                            );
                        }))
                        .child(Icon::new(IconName::X).size(px(9.0))),
                )
            })
            .into_any_element()
    }
}
