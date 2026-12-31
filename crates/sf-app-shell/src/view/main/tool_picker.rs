use super::*;

impl Shell {
    pub fn render_tool_picker(
        &self,
        target: PickerTarget,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tools = self
            .picker_contributions(&target)
            .into_iter()
            .filter_map(|contribution| {
                Some((
                    contribution.view.clone()?,
                    self.contribution_title(contribution),
                    contribution.icon.as_str().to_owned(),
                    contribution
                        .category
                        .as_ref()
                        .map(|category| self.locale.resolve(category)),
                ))
            })
            .collect::<Vec<_>>();
        let selected = self.shell.tool_picker_selected;

        let colors = theme::colors(cx);
        let picker_content = div()
            .p(tokens::spacing::XS)
            .text_color(colors.text_primary)
            .child(
                div()
                    .flex()
                    .w_full()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(6.0))
                    .text_size(tokens::typography::FONT_SM)
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(colors.text_tertiary)
                            .child(
                                Icon::new(IconName::Search)
                                    .size(px(14.0))
                                    .color(colors.text_tertiary),
                            ),
                    )
                    .child(
                        div()
                            .min_w(px(0.0))
                            .flex_1()
                            .py(tokens::spacing::SM)
                            .text_color(if self.shell.tool_picker_query.is_empty() {
                                colors.text_tertiary
                            } else {
                                colors.text_primary
                            })
                            .child(if self.shell.tool_picker_query.is_empty() {
                                self.t("tool-picker.search-placeholder")
                            } else {
                                format!("{}|", self.shell.tool_picker_query)
                            }),
                    ),
            )
            .child(sf_ui_kit::components::separator(cx).my(px(0.0)))
            .children(tools.into_iter().enumerate().map(
                |(index, (view, title, icon, category))| {
                    let target = target.clone();
                    let selected = index == selected;
                    div()
                        .id(ElementId::Name(
                            format!("tool-picker-{}", view.as_str()).into(),
                        ))
                        .w_full()
                        .h(tokens::size::COMPACT_ROW_HEIGHT)
                        .pl(px(6.0))
                        .pr(px(6.0))
                        .rounded(tokens::radius::MENU_ITEM)
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(tokens::typography::FONT_SM)
                        .line_height(tokens::typography::LINE_HEIGHT_SM)
                        .when(selected, |item| {
                            item.bg(colors.accent_base)
                                .text_color(colors.accent_on_accent)
                        })
                        .when(!selected, |item| {
                            item.text_color(colors.text_primary)
                                .hover(move |style| style.bg(colors.surface_hover))
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select_tool_from_picker(target.clone(), view.clone(), window, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .size(px(14.0))
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .child(Icon::new(IconName::for_tool(&icon)).size(px(14.0)).color(
                                    if selected {
                                        colors.accent_on_accent
                                    } else {
                                        colors.text_secondary
                                    },
                                )),
                        )
                        .child(div().min_w(px(0.0)).flex_1().truncate().child(title))
                        .when_some(category, |item, category| {
                            item.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(tokens::typography::FONT_XS)
                                    .child(category),
                            )
                        })
                },
            ));

        sf_ui_kit::components::floating_tree(
            point(
                px(self.shell.tool_picker_anchor.x),
                px(self.shell.tool_picker_anchor.y),
            ),
            point(px(0.0), tokens::popup_gap::FLOATING),
        )
        .child(
            sf_ui_kit::components::floating_panel(
                "tool-picker",
                sf_ui_kit::components::SurfaceVariant::Popover,
                cx,
            )
            .w(px(200.0))
            .max_h(px(248.0))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.close_tool_picker(window, cx);
            }))
            .child(
                scroll_viewport(
                    "tool-picker-scroll",
                    ScrollAxis::Vertical,
                    &self.scroll_states.tool_picker,
                    picker_content,
                    cx,
                )
                .max_h(px(248.0)),
            ),
        )
    }
}
