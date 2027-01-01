use gpui::{Context, IntoElement, prelude::*};

use super::feature::{KeymapFeature, KeymapRowModel, translate};
use super::keystroke::{keymap_menu_label, keystroke_label};
use crate::view::components::{Menu, MenuEntry, MenuItemSpec};
use sf_ui_kit::tokens;

impl KeymapFeature {
    pub(super) fn row_menu(
        &self,
        row: &KeymapRowModel,
        locale: &sf_ui_kit::localization::Localizer,
        cx: &mut Context<Self>,
    ) -> Menu {
        let mut entries = Vec::new();
        for (index, binding) in row.bindings.iter().enumerate() {
            let command = row.command_id.clone();
            let label = keymap_menu_label(
                &translate(locale, "keymap.menu.replace"),
                &keystroke_label(binding),
            );
            let click = cx.listener(move |this, _, _, cx| {
                this.begin_capture(command.clone(), Some(index), cx);
            });
            entries.push(MenuEntry::new(
                MenuItemSpec {
                    id: format!("replace:{index}").into(),
                    label: label.into(),
                    ..MenuItemSpec::default()
                },
                cx,
                move |menu_row| menu_row.on_click(click).into_any_element(),
            ));
        }
        let command = row.command_id.clone();
        let click = cx.listener(move |this, _, _, cx| {
            this.begin_capture(command.clone(), None, cx);
        });
        entries.push(MenuEntry::new(
            MenuItemSpec {
                id: "add".into(),
                label: translate(locale, "keymap.menu.add").into(),
                ..MenuItemSpec::default()
            },
            cx,
            move |menu_row| menu_row.on_click(click).into_any_element(),
        ));
        let command = row.command_id.clone();
        let click = cx.listener(move |this, _, _, cx| {
            this.reset_bindings(command.clone(), cx);
        });
        entries.push(MenuEntry::new(
            MenuItemSpec {
                id: "reset".into(),
                label: translate(locale, "keymap.menu.reset").into(),
                enabled: row.overridden,
                separator_before: true,
                ..MenuItemSpec::default()
            },
            cx,
            move |menu_row| {
                menu_row
                    .when(row.overridden, |menu_row| menu_row.on_click(click))
                    .into_any_element()
            },
        ));
        for (index, binding) in row.bindings.iter().enumerate() {
            let command = row.command_id.clone();
            let label = keymap_menu_label(
                &translate(locale, "keymap.menu.remove"),
                &keystroke_label(binding),
            );
            let click = cx.listener(move |this, _, _, cx| {
                this.remove_binding(command.clone(), index, cx);
            });
            entries.push(MenuEntry::new(
                MenuItemSpec {
                    id: format!("remove:{index}").into(),
                    label: label.into(),
                    danger: true,
                    separator_before: index == 0,
                    ..MenuItemSpec::default()
                },
                cx,
                move |menu_row| menu_row.on_click(click).into_any_element(),
            ));
        }
        Menu::new("keymap-row-menu", entries)
            .padding(tokens::spacing::XS)
            .debug_selector("keymap-row-menu")
    }
}
