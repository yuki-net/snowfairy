use super::*;
use client_shell::main::chrome_settings::{ChromeSettingChange, ChromeSettingsView};
use client_ui_kit::components::{ButtonSize, button};
use client_ui_kit::{theme, tokens};
use gpui::{Context, ElementId, div, px};
use protocol_types::extension_ui::SidebarColumns;

impl SettingsFeature {
    /// バーとレールの表示切り替え。並べ替えは持たず、chrome の表示状態を読み書きする。
    /// 左右のレールは連動しない。ヘッダーの表示切替はここに置かない。
    pub(super) fn render_layout_bars_page(&self, cx: &mut Context<Self>) -> gpui::Div {
        let container = div()
            .w_full()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(15.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::colors(cx).text_primary)
                    .child(self.t("settings.page.layout.bars")),
            )
            .child(
                div()
                    .text_size(tokens::typography::FONT_XS)
                    .text_color(theme::colors(cx).text_tertiary)
                    .child(self.t("settings.layout.bars.hint")),
            );
        let Some(view) = self.chrome_settings(cx) else {
            return container;
        };
        container.child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_3()
                .child(self.layout_rail_row(
                    "layout-left-rail",
                    "settings.field.sidebar-left",
                    view.left_rail,
                    ChromeSettingChange::LeftRail(SidebarColumns::None),
                    ChromeSettingChange::LeftRail(SidebarColumns::One),
                    ChromeSettingChange::LeftRail(SidebarColumns::Two),
                    cx,
                ))
                .child(self.layout_rail_row(
                    "layout-right-rail",
                    "settings.field.sidebar-right",
                    view.right_rail,
                    ChromeSettingChange::RightRail(SidebarColumns::None),
                    ChromeSettingChange::RightRail(SidebarColumns::One),
                    ChromeSettingChange::RightRail(SidebarColumns::Two),
                    cx,
                ))
                .child(self.layout_toggle(
                    "layout-bottom-bar",
                    "settings.field.bar-footer",
                    view.bottom_bar,
                    ChromeSettingChange::BottomBar(!view.bottom_bar),
                    cx,
                ))
                .child(self.layout_toggle(
                    "layout-panel-controls",
                    "settings.field.panel-controls",
                    view.panel_controls,
                    ChromeSettingChange::PanelControls(!view.panel_controls),
                    cx,
                )),
        )
    }

    fn chrome_settings(&self, cx: &gpui::App) -> Option<ChromeSettingsView> {
        let shell = self.shell.as_ref()?.upgrade()?;
        Some(shell.read(cx).chrome_settings_view())
    }

    fn apply_layout_change(&mut self, change: ChromeSettingChange, cx: &mut Context<Self>) {
        if let Some(shell) = self.shell.as_ref().and_then(|shell| shell.upgrade()) {
            shell.update(cx, |shell, cx| shell.apply_chrome_setting(change, cx));
        }
        cx.notify();
    }

    /// 片側のレール行。表示チェックと、オンのときだけ選べる 1 列 / 2 列を持つ。
    #[allow(clippy::too_many_arguments)]
    fn layout_rail_row(
        &self,
        id: &'static str,
        label: &'static str,
        current: SidebarColumns,
        off: ChromeSettingChange,
        one: ChromeSettingChange,
        two: ChromeSettingChange,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let enabled = current != SidebarColumns::None;
        let toggle_change = if enabled { off } else { one };
        let on_toggle =
            cx.listener(move |this, _, _, cx| this.apply_layout_change(toggle_change, cx));
        let checkbox = self.render_checkbox(id.to_owned(), enabled, on_toggle, cx);
        let mut choices = div().flex().items_center().flex_wrap().gap_1();
        for (columns, change) in [(SidebarColumns::One, one), (SidebarColumns::Two, two)] {
            let active = current == columns;
            let choice = button(
                ElementId::Name(
                    format!("settings-layout-rail-{id}-{}", columns.label_key()).into(),
                ),
                self.t(columns.label_key()),
                ButtonSize::Xs,
                cx,
            )
            .px_2()
            .when(active, |button| {
                button.bg(theme::colors(cx).button_background_selected)
            });
            let choice = if enabled {
                let on_pick =
                    cx.listener(move |this, _, _, cx| this.apply_layout_change(change, cx));
                choice.on_click(on_pick)
            } else {
                choice
            };
            choices = choices.child(choice);
        }
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .child(checkbox)
            .child(
                div()
                    .text_size(tokens::typography::FONT_SM)
                    .text_color(theme::colors(cx).text_primary)
                    .child(self.t(label)),
            )
            .child(choices)
    }

    /// 真偽値はチェックボックス 1 つで切り替える。
    fn layout_toggle(
        &self,
        id: &'static str,
        label: &'static str,
        checked: bool,
        change: ChromeSettingChange,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let on_click = cx.listener(move |this, _, _, cx| this.apply_layout_change(change, cx));
        let checkbox = self.render_checkbox(id.to_owned(), checked, on_click, cx);
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .child(checkbox)
            .child(
                div()
                    .text_size(tokens::typography::FONT_SM)
                    .text_color(theme::colors(cx).text_primary)
                    .child(self.t(label)),
            )
    }
}
