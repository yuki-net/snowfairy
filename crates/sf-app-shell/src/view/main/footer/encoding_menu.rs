use crate::view::main::*;
use sf_ui_kit::components::{
    ButtonOptions, ButtonSize, ButtonVariant, IconName, Menu, MenuEntry, MenuIconTone,
    MenuItemSpec, button_with, separator,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Severity {
    Error,
    Warning,
    None,
}

const QUICK_ENCODINGS: &[(&str, Severity)] = &[
    ("ISO-8859-1", Severity::Error),
    ("US-ASCII", Severity::Error),
    ("UTF-16", Severity::Warning),
    ("windows-31j", Severity::Warning),
];

const OTHER_ENCODINGS: &[(&str, Severity)] = &[
    ("Big5", Severity::Error),
    ("Big5-HKSCS", Severity::Error),
    ("CESU-8", Severity::None),
    ("EUC-JP", Severity::Warning),
    ("EUC-KR", Severity::Error),
    ("GB18030", Severity::Warning),
    ("GB2312", Severity::Error),
    ("GBK", Severity::Warning),
    ("IBM-Thai", Severity::Error),
    ("IBM00858", Severity::Error),
    ("IBM01140", Severity::Error),
    ("IBM01141", Severity::Error),
    ("IBM01142", Severity::Error),
    ("IBM01143", Severity::Error),
    ("IBM01144", Severity::Error),
    ("IBM01145", Severity::Error),
    ("IBM01146", Severity::Error),
    ("IBM01147", Severity::Error),
    ("IBM01148", Severity::Error),
    ("IBM01149", Severity::Error),
    ("IBM037", Severity::Error),
    ("IBM1026", Severity::Error),
    ("IBM1047", Severity::Error),
    ("IBM273", Severity::Error),
    ("IBM277", Severity::Error),
    ("IBM278", Severity::Error),
    ("IBM280", Severity::Error),
    ("IBM284", Severity::Error),
    ("IBM285", Severity::Error),
    ("IBM290", Severity::Error),
    ("IBM297", Severity::Error),
    ("IBM420", Severity::Error),
    ("IBM423", Severity::Error),
    ("IBM424", Severity::Error),
    ("IBM437", Severity::Error),
    ("IBM500", Severity::Error),
    ("IBM850", Severity::Error),
    ("IBM852", Severity::Error),
    ("IBM855", Severity::Error),
    ("IBM857", Severity::Error),
    ("IBM860", Severity::Error),
    ("IBM861", Severity::Error),
    ("IBM862", Severity::Error),
    ("IBM863", Severity::Error),
    ("IBM864", Severity::Error),
    ("IBM865", Severity::Error),
    ("IBM866", Severity::Error),
    ("IBM869", Severity::Error),
    ("IBM870", Severity::Error),
    ("IBM871", Severity::Error),
    ("IBM880", Severity::Error),
    ("IBM891", Severity::Error),
    ("IBM903", Severity::Error),
    ("IBM904", Severity::Error),
    ("IBM905", Severity::Error),
    ("IBM918", Severity::Error),
];

fn severity_icon(severity: Severity) -> Option<IconName> {
    match severity {
        Severity::Error => Some(IconName::CircleAlert),
        Severity::Warning => Some(IconName::Problems),
        Severity::None => None,
    }
}

fn severity_tone(severity: Severity) -> MenuIconTone {
    match severity {
        Severity::Error => MenuIconTone::Danger,
        Severity::Warning => MenuIconTone::Warning,
        Severity::None => MenuIconTone::Default,
    }
}

impl Shell {
    fn encoding_row(
        &self,
        name: &'static str,
        severity: Severity,
        show_icon_slot: bool,
        cx: &mut Context<Self>,
    ) -> MenuEntry {
        let click = cx.listener(move |this, _, _, cx| {
            this.request_encoding_change(name, cx);
        });
        let spec = MenuItemSpec {
            id: name.into(),
            label: name.into(),
            icon: severity_icon(severity),
            icon_tone: severity_tone(severity),
            ..MenuItemSpec::default()
        };
        MenuEntry::new_with_icon_slot(spec, show_icon_slot, cx, move |row| {
            row.on_click(click).into_any_element()
        })
    }

    pub(super) fn render_encoding_others_menu(&self, cx: &mut Context<Self>) -> Menu {
        let entries = OTHER_ENCODINGS
            .iter()
            .map(|(name, severity)| self.encoding_row(name, *severity, true, cx))
            .collect();
        Menu::new("encoding-others-menu", entries)
            .padding(tokens::spacing::XS)
            .max_width(px(280.0))
            .min_width(px(180.0))
            .max_height(px(560.0))
            .debug_selector("encoding-others-menu")
    }

    pub(super) fn render_encoding_menu(&self, cx: &mut Context<Self>) -> gpui::Div {
        let colors = theme::colors(cx);
        let mut options = ButtonOptions::new(ButtonSize::Sm);
        options.variant = ButtonVariant::Ghost;
        options.primary = true;
        options.full_width = true;
        let add_bom = button_with(
            "encoding-add-bom",
            self.t("editor.status.encoding-add-bom"),
            options,
            cx,
        );
        let header = div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .truncate()
                    .px(tokens::spacing::SM)
                    .pb(tokens::spacing::XS)
                    .text_center()
                    .text_size(tokens::typography::FONT_MD)
                    .line_height(tokens::typography::LINE_HEIGHT_MD)
                    .text_color(colors.text_primary)
                    .child(self.t("editor.status.encoding-title")),
            )
            .child(add_bom)
            .child(separator(cx));
        let mut entries = QUICK_ENCODINGS
            .iter()
            .map(|(name, severity)| self.encoding_row(name, *severity, true, cx))
            .collect::<Vec<_>>();
        let toggle_others = cx.listener(|this, _, _, cx| {
            this.encoding_others_open = !this.encoding_others_open;
            cx.notify();
        });
        let hover_others = cx.listener(|this, hovered: &bool, _, cx| {
            if *hovered && !this.encoding_others_open {
                this.encoding_others_open = true;
                cx.notify();
            }
        });
        entries.push(MenuEntry::new_with_icon_slot(
            MenuItemSpec {
                id: "encoding-others".into(),
                label: self.t("editor.status.encoding-others").into(),
                submenu: true,
                selected: self.encoding_others_open,
                ..MenuItemSpec::default()
            },
            false,
            cx,
            move |row| {
                row.on_click(toggle_others)
                    .on_hover(hover_others)
                    .into_any_element()
            },
        ));
        let menu = Menu::new("encoding-menu", entries)
            .header(header)
            .padding(tokens::spacing::XS)
            .max_width(px(320.0))
            .min_width(px(196.0))
            .debug_selector("encoding-menu");
        let mut wrapper = div().relative().child(menu);
        if self.encoding_others_open {
            wrapper = wrapper.child(
                div()
                    .absolute()
                    .right_full()
                    .bottom(px(42.0))
                    .mr(px(4.0))
                    .child(self.render_encoding_others_menu(cx)),
            );
        }
        wrapper
    }

    pub(super) fn render_line_ending_menu(&self, cx: &mut Context<Self>) -> Menu {
        let colors = theme::colors(cx);
        let header = div()
            .truncate()
            .px(tokens::spacing::SM)
            .pb(tokens::spacing::XS)
            .text_center()
            .text_size(tokens::typography::FONT_MD)
            .line_height(tokens::typography::LINE_HEIGHT_MD)
            .text_color(colors.text_primary)
            .child(self.t("editor.status.line-ending-title"));
        let entries = ["editor.status.eol-lf", "editor.status.eol-cr"]
            .iter()
            .enumerate()
            .map(|(index, key)| {
                let click = cx.listener(|this, _, _, cx| this.close_status_popups(cx));
                let spec = MenuItemSpec {
                    id: (*key).into(),
                    label: self.t(key).into(),
                    selected: index == 0,
                    ..MenuItemSpec::default()
                };
                MenuEntry::new_with_icon_slot(spec, false, cx, move |row| {
                    row.on_click(click).into_any_element()
                })
            })
            .collect();
        Menu::new("line-ending-menu", entries)
            .header(header)
            .padding(tokens::spacing::XS)
            .max_width(px(360.0))
            .debug_selector("line-ending-menu")
    }
}
