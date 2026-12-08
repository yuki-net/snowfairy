//! パネル外バーのカスタマイズ画面とドラッグ & ドロップ。
//!
//! 編集中だけ各バー項目へドラッグ元・ドロップ先を付け、通常時は既存の
//! クリック操作だけを残す。配置の解決と並び順は [`crate::chrome::ChromeState`]
//! が所有し、ここは操作の入口と表示だけを持つ。

use super::*;
use crate::chrome::declaration;
use crate::chrome::state::ChromeSlot;
use client_ui_kit::components::{ButtonSize, button, icon_button};
use protocol_types::extension_ui::{ChromeRegion, ChromeSlotSource, ChromeSurface, ChromeWidget};

/// 編集中に運ぶバー項目。見た目ごと運ぶため、表示に使うアイコンも持つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DraggedChromeItem {
    pub id: String,
    pub icon: IconName,
}

/// バー項目のドラッグ中に追従する、ボタンそのものの見た目。
/// タブのドラッグ表示は流用せず、押す対象と同じ形にする。
struct ChromeDragPreview {
    icon: IconName,
    label: String,
}

impl Render for ChromeDragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .h(tokens::size::HEADER_BUTTON)
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(tokens::radius::CONTROL)
            .bg(theme::colors(cx).button_background_focused)
            .border_1()
            .border_color(theme::colors(cx).button_border_focused)
            .child(Icon::new(self.icon).size(px(16.0)))
            .text_size(tokens::typography::FONT_SM)
            .text_color(theme::colors(cx).text_primary)
            .child(self.label.clone())
    }
}

mod editor;
mod picker;

impl Shell {
    /// カスタマイズのタブが出ているあいだだけ、バー項目のドラッグとドロップ先を出す。
    pub(super) fn editing_chrome(&self) -> bool {
        self.shell
            .view_visible_in_layout(crate::ids::VIEW_CUSTOMIZE)
    }

    /// バーのカスタマイズを Main のタブとして開く。設定と同じ扱いにする。
    pub(super) fn open_chrome_customizer(
        &mut self,
        surface: ChromeSurface,
        cx: &mut Context<Self>,
    ) {
        self.customize_surface = surface;
        self.custom_shortcut_picker = None;
        self.shell.header_menu_open = false;
        self.shell.workspace_menu_open = false;
        self.shell.settings_menu_open = false;
        self.open_view_in_zone(
            ZonePosition::Main,
            protocol_types::extension_ui::ViewId::new(id::VIEW_CUSTOMIZE),
            cx,
        );
        cx.notify();
    }

    pub(super) fn open_custom_shortcut_picker(
        &mut self,
        surface: ChromeSurface,
        cx: &mut Context<Self>,
    ) {
        self.customize_surface = surface;
        self.custom_shortcut_picker = Some(surface);
        cx.notify();
    }

    pub(super) fn chrome_slot_label(&self, slot: &ChromeSlot) -> String {
        match &slot.source {
            ChromeSlotSource::Command(command) => {
                declaration::command_declaration(command.as_str())
                    .map(|declaration| self.t(declaration.label.as_str()))
                    .unwrap_or_else(|| command.as_str().to_owned())
            }
            ChromeSlotSource::Widget(widget) => self.t(widget.label_key()),
            ChromeSlotSource::Custom(id) => self
                .shell
                .chrome
                .layout()
                .custom_shortcut(id)
                .map(|shortcut| {
                    shortcut
                        .resolved_label
                        .clone()
                        .unwrap_or_else(|| self.t(shortcut.label.as_str()))
                })
                .unwrap_or_else(|| id.clone()),
        }
    }

    fn chrome_slot_icon(&self, slot: &ChromeSlot) -> IconName {
        match &slot.source {
            ChromeSlotSource::Command(command) => declaration::find_command(command.as_str())
                .map(|command| IconName::for_tool(command.icon))
                .unwrap_or(IconName::PanelLeft),
            ChromeSlotSource::Widget(widget) => match widget {
                ChromeWidget::Breadcrumb => IconName::Files,
                ChromeWidget::Status => IconName::Problems,
                ChromeWidget::CursorPosition
                | ChromeWidget::LineEnding
                | ChromeWidget::Encoding => IconName::Pencil,
            },
            ChromeSlotSource::Custom(id) => self
                .shell
                .chrome
                .layout()
                .custom_shortcut(id)
                .map(|shortcut| IconName::for_tool(shortcut.icon.as_str()))
                .unwrap_or(IconName::Plug),
        }
    }

    /// 面と領域の項目を 1 行へ並べる。下バーと左右パネルヘッダーで使う。
    pub(super) fn render_chrome_region(
        &self,
        surface: ChromeSurface,
        region: ChromeRegion,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut row = div().flex().items_center().gap(tokens::spacing::XS);
        for slot in self.shell.chrome.slots(surface, region) {
            if slot.visibility == protocol_types::extension_ui::ChromeItemVisibility::PanelControls
                && !self.shell.show_panel_controls
            {
                continue;
            }
            let content = self.render_chrome_slot(&slot, cx);
            row = row.child(self.chrome_slot_wrapper(content, &slot, cx));
        }
        if self.editing_chrome() {
            row = row.child(self.render_chrome_drop_zone(surface, region, None, cx));
        }
        row
    }

    pub(super) fn render_chrome_slot(
        &self,
        slot: &ChromeSlot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &slot.source {
            ChromeSlotSource::Command(command) => {
                let command = command.clone();
                icon_button(
                    ElementId::Name(slot.id.clone().into()),
                    self.chrome_slot_icon(slot),
                    cx,
                )
                .debug_selector({
                    let id = slot.id.clone();
                    move || id.clone()
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.execute_command(command.clone(), window, cx);
                }))
                .into_any_element()
            }
            ChromeSlotSource::Widget(widget) => self.render_chrome_widget(*widget, cx),
            ChromeSlotSource::Custom(id) => {
                let icon = self.chrome_slot_icon(slot);
                let command = self
                    .shell
                    .chrome
                    .layout()
                    .custom_shortcut(id)
                    .map(|shortcut| shortcut.command.clone());
                let button = icon_button(ElementId::Name(slot.id.clone().into()), icon, cx)
                    .debug_selector({
                        let id = slot.id.clone();
                        move || id.clone()
                    });
                button
                    .when_some(command, |button, command| {
                        button.on_click(cx.listener(move |this, _, window, cx| {
                            this.execute_command(command.clone(), window, cx);
                        }))
                    })
                    .into_any_element()
            }
        }
    }

    /// 編集中だけドラッグ元とドロップ先を足す。通常時は子要素をそのまま返す。
    pub(super) fn chrome_slot_wrapper(
        &self,
        content: AnyElement,
        slot: &ChromeSlot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.editing_chrome() {
            return content;
        }
        let label = self.chrome_slot_label(slot);
        let icon = self.chrome_slot_icon(slot);
        let drag = DraggedChromeItem {
            id: slot.id.clone(),
            icon,
        };
        let preview_label = label.clone();
        let preview_icon = icon;
        let drop_id = slot.id.clone();
        let surface = slot.surface;
        let region = slot.region;
        div()
            .id(ElementId::Name(format!("chrome-edit-{}", slot.id).into()))
            .cursor(CursorStyle::OpenHand)
            .on_drag(drag, move |_, _, _, cx| {
                cx.new(|_| ChromeDragPreview {
                    icon: preview_icon,
                    label: preview_label.clone(),
                })
            })
            .on_drop(
                cx.listener(move |this, dragged: &DraggedChromeItem, _, cx| {
                    this.drop_chrome_item(dragged, surface, region, Some(&drop_id), cx);
                }),
            )
            .child(content)
            .into_any_element()
    }

    /// 編集中のドロップ先。置ける場所は破線のゴースト枠で示し、「＋」の箱は置かない。
    pub(super) fn render_chrome_drop_zone(
        &self,
        surface: ChromeSurface,
        region: ChromeRegion,
        before: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let before = before.map(str::to_owned);
        div()
            .id(ElementId::Name(
                format!("chrome-drop-{}-{region:?}", surface.id()).into(),
            ))
            .h(px(22.0))
            .w(px(28.0))
            .rounded(tokens::radius::CONTROL)
            .border_1()
            .border_dashed()
            .border_color(theme::colors(cx).border_default)
            .on_drop(
                cx.listener(move |this, dragged: &DraggedChromeItem, _, cx| {
                    this.drop_chrome_item(dragged, surface, region, before.as_deref(), cx);
                }),
            )
            .into_any_element()
    }

    /// 編集中だけバーの置き場所を示す破線の枠。ヘッダー・左右パネルのタブ列・
    /// フッターへ付け、通常時は付けない。
    pub(super) fn chrome_drop_frame<S: gpui::Styled>(&self, bar: S, cx: &mut Context<Self>) -> S {
        if self.editing_chrome() {
            bar.border_1()
                .border_dashed()
                .border_color(theme::colors(cx).text_tertiary)
                .rounded(tokens::radius::CONTROL)
        } else {
            bar
        }
    }

    fn drop_chrome_item(
        &mut self,
        dragged: &DraggedChromeItem,
        surface: ChromeSurface,
        region: ChromeRegion,
        before: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if dragged.id == before.unwrap_or_default() {
            return;
        }
        if self
            .shell
            .chrome
            .move_slot(&dragged.id, surface, region, before)
        {
            self.customize_surface = surface;
            cx.notify();
        }
    }

    fn hide_chrome_item(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.shell.chrome.set_slot_hidden(id, true) {
            cx.notify();
        }
    }

    pub(super) fn customize_chrome_command(
        &mut self,
        command: &protocol_types::extension_ui::CommandId,
        cx: &mut Context<Self>,
    ) -> bool {
        match command.as_str() {
            id::COMMAND_CUSTOMIZE_CHROME => {
                let surface = self.customize_surface;
                self.open_chrome_customizer(surface, cx);
                true
            }
            _ => false,
        }
    }
}

impl Shell {
    /// 登録済みコマンドからカスタムショートカットの候補を集める。
    fn shortcut_candidates(
        &self,
    ) -> Vec<(
        String,
        protocol_types::extension_ui::MessageId,
        Option<String>,
        protocol_types::extension_ui::CommandId,
        protocol_types::extension_ui::IconId,
    )> {
        let mut candidates = Vec::new();
        for command in declaration::BUILTIN_COMMANDS {
            let declaration = command.declaration();
            candidates.push((
                self.t(declaration.label.as_str()),
                declaration.label,
                None,
                declaration.id,
                declaration.icon,
            ));
        }
        for contribution in self
            .feature_registry
            .contributions(protocol_types::extension_ui::UiSlot::CommandPalette)
        {
            if let Some(command) = contribution.command.clone() {
                let label = self.locale.resolve(&contribution.title);
                // 組み込みコマンドはコア Localizer に追従させる。拡張由来だけ解決結果を持つ。
                let resolved = declaration::find_command(command.as_str())
                    .is_none()
                    .then(|| label.clone());
                candidates.push((
                    label,
                    contribution.title.clone(),
                    resolved,
                    command,
                    contribution.icon.clone(),
                ));
            }
        }
        for (view, command) in self.feature_registry.view_open_commands() {
            if let Some(declaration) = self.feature_registry.declaration(view) {
                let label = self.contribution_title(declaration);
                // 拡張 View だけ作成時の解決結果を保持し、組み込み View はコアで解決する。
                let resolved = (self.extension_view_titles.contains_key(view)
                    || !view.as_str().starts_with("snowfairy.view."))
                .then(|| label.clone());
                candidates.push((
                    label,
                    declaration.title.clone(),
                    resolved,
                    command.clone(),
                    declaration.icon.clone(),
                ));
            }
        }
        let mut seen = std::collections::HashSet::new();
        candidates.retain(|(_, _, _, command, _)| seen.insert(command.as_str().to_owned()));
        candidates.sort_by(|a, b| a.0.cmp(&b.0));
        candidates
    }
}

#[cfg(test)]
mod tests;
