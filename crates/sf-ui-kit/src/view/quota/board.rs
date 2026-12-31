use gpui::{App, Div, ScrollWheelEvent, Window, div, prelude::*, px};

use crate::model::localization::Localizer;
use crate::view::components::{ScrollState, scroll_items_viewport};
use crate::view::{theme, tokens};

use super::data::{
    QuotaDisplayMode, QuotaProvider, QuotaWindow, format_reset_minutes, quota_pace,
};
use super::widgets::{all_quota_providers, quota_brand_mark, quota_track};

fn resolve(locale: &Localizer, key: &str) -> String {
    locale.resolve(&sf_protocol::localization::MessageId::new(key))
}

fn usage_row(
    provider: &QuotaProvider,
    window: &QuotaWindow,
    layer_index: usize,
    locale: &Localizer,
    cx: &App,
) -> Div {
    let colors = theme::colors(cx);
    let pace = quota_pace(window);
    let ended = window.ended();
    let time_label = resolve(
        locale,
        match provider.options.mode {
            QuotaDisplayMode::Remaining => "quota.time-left",
            QuotaDisplayMode::Used => "quota.elapsed",
        },
    );
    div()
        .flex()
        .items_start()
        .gap(tokens::spacing::MD)
        .child(
            div()
                .w(px(32.0))
                .flex_shrink_0()
                .pt(px(2.0))
                .font_family("Cascadia Mono")
                .text_size(tokens::typography::FONT_XS)
                .line_height(tokens::typography::LINE_HEIGHT_SM)
                .text_color(colors.text_secondary)
                .child(window.label),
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
                        .items_center()
                        .gap(tokens::spacing::SM)
                        .child(div().min_w(px(0.0)).flex_1().child(quota_track(
                            provider,
                            window,
                            layer_index,
                            6.0,
                            tokens::radius::INSET,
                            false,
                            cx,
                        )))
                        .child(
                            div()
                                .w(px(40.0))
                                .flex_shrink_0()
                                .text_right()
                                .font_family("Cascadia Mono")
                                .text_size(tokens::typography::FONT_CAPTION)
                                .line_height(tokens::typography::LINE_HEIGHT_SM)
                                .text_color(if ended {
                                    colors.text_tertiary
                                } else {
                                    colors.text_primary
                                })
                                .child(format!("{}%", provider.amount_pct(window))),
                        )
                        .child(
                            div()
                                .w(px(80.0))
                                .flex_shrink_0()
                                .text_right()
                                .font_family("Cascadia Mono")
                                .text_size(tokens::typography::FONT_XS)
                                .line_height(tokens::typography::LINE_HEIGHT_SM)
                                .text_color(colors.text_tertiary)
                                .child(format!("↻ {}", format_reset_minutes(window.reset_minutes))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(tokens::typography::FONT_XS)
                        .line_height(tokens::typography::LINE_HEIGHT_SM)
                        .text_color(colors.text_tertiary)
                        .child(format!("{time_label} {}%", provider.time_pct(window)))
                        .child(format!(
                            "{} {}",
                            pace.arrow(),
                            resolve(locale, pace.label_key())
                        )),
                ),
        )
}

fn usage_card(provider: &QuotaProvider, locale: &Localizer, cx: &App) -> Div {
    let colors = theme::colors(cx);
    let ended = provider.ended();
    let mode_badge = resolve(locale, provider.options.mode.label_key());
    let disabled_badge = resolve(locale, "quota.disabled");
    div()
        .flex()
        .flex_col()
        .gap(tokens::spacing::SM)
        .rounded(tokens::radius::SURFACE)
        .bg(colors.surface_raised)
        .p(tokens::spacing::MD)
        .when(!provider.enabled, |card| card.opacity(0.55))
        .child(
            div()
                .flex()
                .items_center()
                .gap(tokens::spacing::SM)
                .child(quota_brand_mark(provider.id, ended, 14.0, cx))
                .child(
                    div()
                        .text_size(tokens::typography::FONT_SM)
                        .line_height(tokens::typography::LINE_HEIGHT_SM)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(colors.text_primary)
                        .child(provider.name()),
                )
                .child(
                    div()
                        .text_size(tokens::typography::FONT_XS)
                        .line_height(tokens::typography::LINE_HEIGHT_SM)
                        .text_color(colors.text_tertiary)
                        .child(provider.plan()),
                )
                .child(
                    div()
                        .ml_auto()
                        .flex()
                        .items_center()
                        .gap(tokens::spacing::XS)
                        .when(!provider.enabled, |badges| {
                            badges.child(
                                div()
                                    .rounded(tokens::radius::INSET)
                                    .bg(colors.surface_panel)
                                    .px(px(6.0))
                                    .text_size(tokens::typography::FONT_XS)
                                    .line_height(tokens::typography::LINE_HEIGHT_SM)
                                    .text_color(colors.text_tertiary)
                                    .child(disabled_badge),
                            )
                        })
                        .child(
                            div()
                                .rounded(tokens::radius::INSET)
                                .bg(colors.surface_panel)
                                .px(px(6.0))
                                .text_size(tokens::typography::FONT_XS)
                                .line_height(tokens::typography::LINE_HEIGHT_SM)
                                .text_color(colors.text_secondary)
                                .child(mode_badge),
                        ),
                ),
        )
        .children(
            provider
                .windows()
                .iter()
                .enumerate()
                .map(|(index, window)| usage_row(provider, window, index, locale, cx)),
        )
}

pub fn quota_usage_board(state: &ScrollState, locale: &Localizer, cx: &App) -> Div {
    let colors = theme::colors(cx);
    let providers = all_quota_providers(cx);
    let content = div().w_full().flex().justify_center().child(
        div()
            .w_full()
            .max_w(tokens::size::USAGE_BOARD_WIDTH)
            .flex()
            .flex_col()
            .gap(tokens::spacing::MD)
            .px(tokens::spacing::LG)
            .py(tokens::spacing::LG)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(tokens::spacing::XS)
                    .child(
                        div()
                            .text_size(tokens::typography::FONT_TITLE)
                            .line_height(tokens::typography::LINE_HEIGHT_TITLE)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(colors.text_primary)
                            .child(resolve(locale, "view.quota")),
                    )
                    .child(
                        div()
                            .text_size(tokens::typography::FONT_SM)
                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                            .text_color(colors.text_tertiary)
                            .child(resolve(locale, "quota.board.hint")),
                    ),
            )
            .children(
                providers
                    .iter()
                    .map(|provider| usage_card(provider, locale, cx)),
            ),
    );
    let on_scroll = |_: &ScrollWheelEvent, _: &mut Window, _: &mut App| {};
    div().size_full().child(
        scroll_items_viewport(
            "quota-usage-board-scroll",
            state,
            vec![content],
            px(0.0),
            on_scroll,
            cx,
        )
        .flex_1()
        .min_h(px(0.0)),
    )
}
