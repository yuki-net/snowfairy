use crate::HeaderMenuSection as MenuId;
use crate::model::chrome as declaration;
use gpui::{ElementId, SharedString};
use sf_protocol::extension_ui::{MenuDeclaration, MenuItemDeclaration};
use sf_ui_kit::components::{Menu, MenuEntry, MenuItemSpec, Popup, PopupPlacement, PopupScope};

use super::*;

impl Shell {
    pub fn render_header_menu(
        &self,
        scope: &PopupScope,
        max_height: Pixels,
        cx: &mut Context<Self>,
    ) -> Menu {
        let active = self.shell.header_menu_section;
        let entries = self
            .shell
            .chrome_declarations
            .menus()
            .into_iter()
            .filter_map(|menu| {
                let id = declaration::menu_section(&menu.id)?;
                let label = format!("{id:?}");
                let submenu =
                    (active == Some(id)).then(|| self.render_header_submenu(id, max_height, cx));
                Some(MenuEntry::new(
                    self.header_menu_root_spec(id, menu, active == Some(id)),
                    cx,
                    |row| {
                        let row = row
                            .debug_selector(move || format!("header-menu-root-{label}"))
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.select_header_menu(id, cx);
                                }
                            }))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.select_header_menu(id, cx)),
                            );
                        Popup::new(row, PopupPlacement::Right, scope.clone())
                            .when_some(submenu, |popup, submenu| popup.content(submenu))
                            .into_any_element()
                    },
                ))
            })
            .collect();
        Menu::new("header-menu-column", entries).debug_selector("header-menu-panel")
    }

    fn header_menu_root_spec(
        &self,
        menu: MenuId,
        root: &MenuDeclaration,
        selected: bool,
    ) -> MenuItemSpec {
        MenuItemSpec {
            id: format!("header-menu-root-{menu:?}").into(),
            label: self.t(root.label.as_str()).into(),
            shortcut: None,
            icon: Some(IconName::for_tool(root.icon.as_str())),
            enabled: true,
            selected,
            indent: 0,
            tree: None,
            submenu: true,
            separator_before: false,
            ..MenuItemSpec::default()
        }
    }

    fn render_header_submenu(
        &self,
        menu: MenuId,
        max_height: Pixels,
        cx: &mut Context<Self>,
    ) -> Menu {
        let menu_name = declaration::menu_name(menu);
        let mut entries = self
            .shell
            .chrome_declarations
            .menu_items(menu_name)
            .into_iter()
            .map(|item| self.header_item_entry(item, cx))
            .collect::<Vec<_>>();
        if menu == MenuId::View {
            entries.extend(self.panel_visibility_entries().into_iter().enumerate().map(
                |(index, (panel_id, label, _))| {
                    MenuEntry::new(
                        MenuItemSpec {
                            id: format!("panel_id-visibility-{}", panel_id.as_str()).into(),
                            label: label.into(),
                            shortcut: None,
                            icon: None,
                            enabled: true,
                            selected: false,
                            indent: 0,
                            tree: None,
                            submenu: false,
                            separator_before: index == 0,
                            ..MenuItemSpec::default()
                        },
                        cx,
                        |row| {
                            row.on_click(cx.listener(move |this, _, window, cx| {
                                this.toggle_panel_visibility(panel_id.clone(), cx);
                                this.close_header_menu(cx);
                                sf_ui_kit::gpui_compat::focus(window, &this.focus_handle, cx);
                            }))
                            .into_any_element()
                        },
                    )
                },
            ));
        }
        Menu::new(
            ElementId::Name(format!("header-submenu-{menu:?}").into()),
            entries,
        )
        .debug_selector(format!("header-submenu-{menu:?}"))
        .max_height(max_height)
    }

    fn header_item_entry(&self, item: &MenuItemDeclaration, cx: &mut Context<Self>) -> MenuEntry {
        let id = item.id.clone();
        let command = item.command.clone();
        let enabled = command.is_some();
        let icon = command
            .as_ref()
            .and_then(|command| self.shell.chrome_declarations.command(command.as_str()))
            .map(|command| IconName::for_tool(command.icon.as_str()));
        let shortcut = command
            .as_ref()
            .and_then(|command| menu_shortcut(cx, command))
            .or_else(|| item.shortcut_hint.clone().map(SharedString::from));
        let action = command.clone();
        let debug_id = id.clone();
        MenuEntry::new(
            MenuItemSpec {
                id: format!("header-menu-item-{id}").into(),
                label: self.t(item.label.as_str()).into(),
                shortcut,
                icon,
                enabled,
                selected: false,
                indent: 0,
                tree: None,
                submenu: false,
                separator_before: item.separator_before,
                ..MenuItemSpec::default()
            },
            cx,
            |row| {
                row.debug_selector(move || format!("header-menu-item-{debug_id}"))
                    .when(enabled, |row| {
                        row.on_click(cx.listener(move |this, _, window, cx| {
                            this.close_header_menu(cx);
                            if let Some(command) = action.clone() {
                                this.execute_command(command, window, cx);
                            }
                        }))
                    })
                    .into_any_element()
            },
        )
    }
}

/// メニューでは Keymap の表示を `Ctrl+S` 形式へ詰める。
fn menu_shortcut(
    cx: &gpui::App,
    command: &sf_protocol::extension_ui::CommandId,
) -> Option<SharedString> {
    let label = crate::shortcut_label(cx, command);
    if label.is_empty() {
        return None;
    }
    Some(
        label
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("+")
            .into(),
    )
}

#[cfg(all(test, debug_assertions))]
mod tests;
