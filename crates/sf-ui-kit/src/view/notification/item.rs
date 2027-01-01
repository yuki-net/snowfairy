use gpui::{Div, ElementId, SharedString, Stateful, div, prelude::*, px};

use super::{Severity, Store};
use crate::view::components::Icon;
use crate::view::{theme, tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationPlacement {
    List,
    Toast,
}

fn remove_badge(id: u64, placement: NotificationPlacement, cx: &gpui::App) -> Stateful<Div> {
    let colors = theme::colors(cx);
    let badge_id = match placement {
        NotificationPlacement::List => format!("notification-delete-{id}"),
        NotificationPlacement::Toast => format!("notification-toast-delete-{id}"),
    };
    div()
        .id(SharedString::from(badge_id))
        .size(px(14.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(colors.border_default)
        .bg(colors.surface_raised)
        .text_size(tokens::typography::FONT_SM)
        .line_height(tokens::typography::FONT_SM)
        .text_color(colors.text_secondary)
        .cursor_pointer()
        .occlude()
        .hover(move |style| {
            style
                .border_color(colors.status_danger_text)
                .bg(colors.surface_hover)
                .text_color(colors.status_danger_text)
        })
        .child("×")
        .on_click(move |_, _, cx| match placement {
            NotificationPlacement::List => cx.global_mut::<Store>().delete(id),
            NotificationPlacement::Toast => cx.global_mut::<Store>().dismiss_popup(id),
        })
}

/// 通知 1 件。重大度アイコン・タイトル・本文・時刻・ホバー時の削除バッジを共通化する。
#[allow(clippy::too_many_arguments)]
pub fn notification_item(
    id: u64,
    severity: Severity,
    title: impl Into<SharedString>,
    message: impl Into<SharedString>,
    time_label: Option<SharedString>,
    unread: bool,
    hovered: bool,
    placement: NotificationPlacement,
    cx: &gpui::App,
) -> Stateful<Div> {
    let colors = theme::colors(cx);
    let title = title.into();
    let message = message.into();
    let row_id = match placement {
        NotificationPlacement::List => ElementId::Name(format!("notification-row-{id}").into()),
        NotificationPlacement::Toast => ElementId::Name(format!("notification-toast-{id}").into()),
    };
    let mut row = div()
        .id(row_id)
        .debug_selector(move || match placement {
            NotificationPlacement::List => format!("notification-row-{id}"),
            NotificationPlacement::Toast => format!("notification-toast-{id}"),
        })
        .w_full()
        .min_w(px(0.0))
        .flex()
        .items_start()
        .gap(tokens::spacing::SM)
        .child(
            div()
                .mt(px(2.0))
                .flex_shrink_0()
                .text_color(colors.text_secondary)
                .child(Icon::new(severity.icon()).size(tokens::size::ICON_MD)),
        )
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .flex_col()
                .gap(tokens::spacing::XS)
                .child(
                    div()
                        .flex()
                        .min_w(px(0.0))
                        .items_start()
                        .gap(tokens::spacing::SM)
                        .child(
                            div()
                                .min_w(px(0.0))
                                .flex_1()
                                .text_size(tokens::typography::FONT_MENU)
                                .line_height(tokens::typography::LINE_HEIGHT_MENU)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(colors.text_primary)
                                .child(title),
                        )
                        .child(
                            div()
                                .relative()
                                .flex()
                                .h(tokens::size::INLINE_HEIGHT)
                                .flex_shrink_0()
                                .items_center()
                                .justify_end()
                                .gap(px(6.0))
                                .when(placement == NotificationPlacement::List && unread, |meta| {
                                    meta.child(
                                        div().size(px(6.0)).rounded_full().bg(colors.accent_base),
                                    )
                                })
                                .when_some(time_label.clone().filter(|_| !hovered), |meta, time| {
                                    meta.child(
                                        div()
                                            .text_size(tokens::typography::FONT_SM)
                                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                                            .text_color(colors.text_tertiary)
                                            .child(time),
                                    )
                                })
                                .when(hovered, |meta| {
                                    meta.child(
                                        div()
                                            .absolute()
                                            .top(px(-4.0))
                                            .right(px(-4.0))
                                            .child(remove_badge(id, placement, cx)),
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .text_size(tokens::typography::FONT_MENU)
                        .line_height(tokens::typography::LINE_HEIGHT_MENU)
                        .text_color(colors.text_secondary)
                        .child(message),
                ),
        );
    match placement {
        NotificationPlacement::List => {
            row = row
                .rounded(tokens::radius::SURFACE)
                .px(tokens::spacing::SM)
                .py(tokens::spacing::SM)
                .cursor_pointer()
                .hover(move |style| style.bg(colors.surface_raised))
                .on_click(move |_, _, cx| {
                    cx.global_mut::<Store>().set_read(id, true);
                });
        }
        NotificationPlacement::Toast => {
            row = row.p(tokens::spacing::MD);
        }
    }
    row
}
