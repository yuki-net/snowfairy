use super::*;
use client_shell::main::chrome_settings::{ChromeSettingChange, ChromeSettingsView};
use client_ui_kit::components::{ButtonSize, button};
use client_ui_kit::{theme, tokens};
use gpui::{Context, ElementId, div, px};
use protocol_types::extension_ui::{SidebarColumns, TabDisplay};

impl SettingsFeature {
    /// バーとタブの表示切り替え。並べ替えは持たず、chrome の表示状態を読み書きする。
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
                .child(self.layout_toggle(
                    "layout-top-bar",
                    "settings.field.bar-header",
                    view.top_bar,
                    ChromeSettingChange::TopBar(!view.top_bar),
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
                ))
                .child(
                    self.layout_choice(
                        "settings.field.tab-display",
                        TabDisplay::ALL
                            .into_iter()
                            .map(|display| {
                                (
                                    display.label_key(),
                                    display == view.tab_display,
                                    ChromeSettingChange::TabDisplay(display),
                                )
                            })
                            .collect(),
                        cx,
                    ),
                )
                .child(
                    self.layout_choice(
                        "settings.field.sidebar-columns",
                        SidebarColumns::ALL
                            .into_iter()
                            .map(|columns| {
                                (
                                    columns.label_key(),
                                    columns == view.sidebar_columns,
                                    ChromeSettingChange::SidebarColumns(columns),
                                )
                            })
                            .collect(),
                        cx,
                    ),
                ),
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

    /// 設定の他の項目と同じ「ラベル列＋操作列」の行。
    fn layout_row(&self, label: String, control: gpui::AnyElement, cx: &gpui::App) -> gpui::Div {
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_4()
            .child(
                div()
                    .w(px(150.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .text_size(tokens::typography::FONT_SM)
                    .text_color(theme::colors(cx).text_primary)
                    .child(label),
            )
            .child(div().flex_1().min_w(px(0.0)).child(control))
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

    /// 数少ない選択肢は、候補パネルを開かずその場に並べる。
    fn layout_choice(
        &self,
        label: &'static str,
        options: Vec<(&'static str, bool, ChromeSettingChange)>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut choices = div().flex().items_center().flex_wrap().gap_1();
        for (option_label, active, change) in options {
            let id = format!("settings-layout-choice-{option_label}");
            choices = choices.child(
                button(
                    ElementId::Name(id.into()),
                    self.t(option_label),
                    ButtonSize::Xs,
                    cx,
                )
                .px_2()
                .when(active, |button| {
                    button.bg(theme::colors(cx).button_background_selected)
                })
                .on_click(cx.listener(move |this, _, _, cx| this.apply_layout_change(change, cx))),
            );
        }
        self.layout_row(self.t(label), choices.into_any_element(), cx)
    }
}
