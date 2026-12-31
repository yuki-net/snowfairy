use super::*;
use sf_ui_kit::components::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, Menu, MenuEntry, MenuItemSpec, Popup,
    PopupPlacement, PopupScope, SearchInput, SearchInputEvent, button_with,
};

impl Shell {
    pub(super) fn render_branch_picker(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut options = ButtonOptions::new(ButtonSize::Md);
        options.variant = ButtonVariant::Bare;
        let trigger = button_with(
            "header-branch",
            div()
                .flex()
                .items_center()
                .gap(tokens::spacing::XS)
                .child(
                    Icon::new(IconName::Git)
                        .size(tokens::size::HEADER_ICON)
                        .color(theme::colors(cx).text_primary),
                )
                .child(self.t("git.branch.label"))
                .child(
                    Icon::new(IconName::ChevronDown)
                        .size(px(12.0))
                        .color(theme::colors(cx).text_primary),
                ),
            options,
            cx,
        )
        .debug_selector(|| "branch-menu-trigger".into())
        .on_click(cx.listener(|this, _, window, cx| this.toggle_branch_menu(window, cx)));
        let open = self.branch_open;
        Popup::new(trigger, PopupPlacement::BelowStart, PopupScope::default())
            .offset_y(px(6.0))
            .on_dismiss(cx.listener(|this, _: &(), _, cx| this.close_branch_menu(cx)))
            .when(open, |popup| {
                popup.content(self.render_branch_menu(window, cx))
            })
    }

    pub(super) fn close_branch_menu(&mut self, cx: &mut Context<Self>) {
        if self.branch_open {
            self.branch_open = false;
            cx.notify();
        }
    }

    fn toggle_branch_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.branch_open {
            self.branch_open = false;
        } else {
            self.shell.workspace_menu_open = false;
            self.branch_open = true;
            self.branch_local_open = true;
            self.branch_remote_open = true;
            if self.branch_search.is_none() {
                let placeholder = self.t("git.branch.search-placeholder");
                let input = cx.new(|cx| SearchInput::new(&placeholder, cx));
                let subscription = cx.subscribe(&input, |this, _, event, cx| {
                    if let SearchInputEvent::Changed(text) = event {
                        this.branch_query = text.clone();
                        cx.notify();
                    }
                });
                self.branch_search = Some(input);
                self._branch_search_subscription = Some(subscription);
            }
            if let Some(search) = &self.branch_search {
                let focus = search.read(cx).focus_handle(cx);
                sf_ui_kit::gpui_compat::focus(window, &focus, cx);
            }
        }
        cx.notify();
    }

    fn render_branch_menu(&self, window: &Window, cx: &mut Context<Self>) -> Menu {
        let spec = |id: &str,
                    label: String,
                    icon: Option<IconName>,
                    enabled: bool,
                    separator_before: bool,
                    danger: bool| MenuItemSpec {
            id: id.to_owned().into(),
            label: label.into(),
            icon,
            enabled,
            separator_before,
            danger,
            ..MenuItemSpec::default()
        };
        let mut entries = Vec::new();
        entries.push(MenuEntry::new(
            spec(
                "branch-create",
                self.t("git.branch.menu.create"),
                Some(IconName::FilePlus),
                false,
                false,
                false,
            ),
            cx,
            |row| row.into_any_element(),
        ));
        let local = spec(
            "branch-local",
            self.t("git.branch.menu.local"),
            Some(if self.branch_local_open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            }),
            true,
            true,
            false,
        );
        entries.push(MenuEntry::new(local, cx, |row| {
            row.debug_selector(|| "branch-menu-local".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.branch_local_open = !this.branch_local_open;
                    cx.notify();
                }))
                .into_any_element()
        }));
        if self.branch_local_open {
            entries.push(MenuEntry::new(
                spec(
                    "branch-status",
                    self.t("git.branch.menu.unavailable"),
                    Some(IconName::Search),
                    false,
                    false,
                    false,
                ),
                cx,
                |row| row.into_any_element(),
            ));
        }
        let remote = spec(
            "branch-remote",
            self.t("git.branch.menu.remote"),
            Some(if self.branch_remote_open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            }),
            true,
            true,
            false,
        );
        entries.push(MenuEntry::new(remote, cx, |row| {
            row.debug_selector(|| "branch-menu-remote".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.branch_remote_open = !this.branch_remote_open;
                    cx.notify();
                }))
                .into_any_element()
        }));
        if self.branch_remote_open {
            let mut item = spec(
                "branch-remote-unavailable",
                self.t("git.branch.menu.remote-unavailable"),
                Some(IconName::Git),
                false,
                false,
                false,
            );
            item.indent = 1;
            entries.push(MenuEntry::new(item, cx, |row| row.into_any_element()));
        }
        entries.push(MenuEntry::new(
            spec(
                "branch-error",
                self.t("git.branch.menu.no-repo"),
                Some(IconName::Problems),
                false,
                true,
                true,
            ),
            cx,
            |row| row.into_any_element(),
        ));
        let max_height = px(450.0).min((window.viewport_size().height - px(56.0)).max(px(80.0)));
        let mut menu = Menu::new("branch-menu", entries)
            .debug_selector("branch-menu-panel")
            .min_width(px(320.0))
            .max_height(max_height);
        if let Some(search) = &self.branch_search {
            menu = menu.header(div().p(px(8.0)).child(search.clone()));
        }
        menu
    }
}
