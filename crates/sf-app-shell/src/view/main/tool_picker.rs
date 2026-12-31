use super::*;
use sf_ui_kit::components::{
    Icon, IconName, Menu, MenuEntry, MenuItemSpec, MenuRowSize, SurfaceVariant, form, separator,
};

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
                ))
            })
            .collect::<Vec<_>>();
        let selected = self.shell.tool_picker_selected;
        let colors = theme::colors(cx);
        let entries = tools
            .into_iter()
            .enumerate()
            .map(|(index, (view, title, icon))| {
                let spec = MenuItemSpec {
                    id: format!("tool-picker-{}", view.as_str()).into(),
                    label: title.into(),
                    icon: Some(IconName::for_tool(&icon)),
                    selected: selected == index as i32,
                    size: MenuRowSize::Dense,
                    enabled: true,
                    ..MenuItemSpec::default()
                };
                let picker_target = target.clone();
                let row_view = view.clone();
                let on_click = cx.listener(move |this, _, window, cx| {
                    this.select_tool_from_picker(
                        picker_target.clone(),
                        row_view.clone(),
                        window,
                        cx,
                    );
                });
                let debug_view = view.as_str().to_owned();
                MenuEntry::new_with_icon_slot(spec, true, cx, move |row| {
                    row.debug_selector(move || format!("tool-picker-{debug_view}"))
                        .on_click(on_click)
                        .into_any_element()
                })
            })
            .collect::<Vec<_>>();
        let query = self.shell.tool_picker_query.clone();
        let placeholder = self.t("tool-picker.search-placeholder");
        let search = form::plain_search_frame(cx)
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
                    .text_color(if query.is_empty() {
                        colors.text_tertiary
                    } else {
                        colors.text_primary
                    })
                    .child(if query.is_empty() {
                        placeholder
                    } else {
                        format!("{query}|")
                    }),
            );
        let header = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .child(search)
            .child(separator(cx).my(px(0.0)));
        let menu = Menu::new("tool-picker-menu", entries)
            .debug_selector("tool-picker")
            .variant(SurfaceVariant::Popover)
            .max_width(px(200.0))
            .min_width(px(170.0))
            .max_height(px(248.0))
            .header(header);
        sf_ui_kit::components::floating_tree(
            point(
                px(self.shell.tool_picker_anchor.x),
                px(self.shell.tool_picker_anchor.y),
            ),
            point(px(0.0), tokens::popup_gap::FLOATING),
        )
        .child(
            div()
                .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                    this.close_tool_picker(window, cx);
                }))
                .child(menu),
        )
    }
}
