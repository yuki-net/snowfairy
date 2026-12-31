use gpui::{App, Div, Pixels, Rgba, Window, canvas, div, point, prelude::*, px};

use crate::model::localization::Localizer;
use crate::view::components::{ButtonOptions, ButtonSize, ButtonVariant, button_with};
use crate::view::{theme, tokens};

use super::data::{QuotaProvider, format_reset_minutes, quota_pace};
use super::widgets::{quota_brand_mark, quota_track};

fn stroke_arc(
    window: &mut Window,
    center: gpui::Point<Pixels>,
    radius: f32,
    start: f32,
    end: f32,
    color: Rgba,
) {
    let segments = (((end - start).abs() * 10.0).ceil() as usize).max(8);
    let mut builder = gpui::PathBuilder::stroke(px(2.5));
    for index in 0..=segments {
        let ratio = index as f32 / segments as f32;
        let angle = start + (end - start) * ratio;
        let x = center.x + px(radius * angle.cos());
        let y = center.y + px(radius * angle.sin());
        if index == 0 {
            builder.move_to(point(x, y));
        } else {
            builder.line_to(point(x, y));
        }
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

fn quota_rings(provider: &QuotaProvider, cx: &App) -> Div {
    let colors = theme::colors(cx);
    let layers = provider
        .layers()
        .iter()
        .enumerate()
        .map(|(index, window)| {
            let color = if window.ended() {
                colors.text_disabled
            } else {
                provider.id.layer_color(index)
            };
            (
                14.5 - index as f32 * 4.0,
                color,
                provider.amount_pct(window),
            )
        })
        .collect::<Vec<_>>();
    let background = colors.surface_raised;
    div().size(px(34.0)).flex_shrink_0().child(
        canvas(
            move |_, _, _| (),
            move |bounds, _, window, _| {
                let center = point(
                    bounds.origin.x + bounds.size.width / 2.0,
                    bounds.origin.y + bounds.size.height / 2.0,
                );
                for (radius, color, pct) in &layers {
                    stroke_arc(
                        window,
                        center,
                        *radius,
                        -std::f32::consts::FRAC_PI_2,
                        std::f32::consts::FRAC_PI_2 * 1.5,
                        background,
                    );
                    if *pct > 0 {
                        let end = -std::f32::consts::FRAC_PI_2
                            + std::f32::consts::TAU * (*pct as f32 / 100.0);
                        stroke_arc(
                            window,
                            center,
                            *radius,
                            -std::f32::consts::FRAC_PI_2,
                            end,
                            *color,
                        );
                    }
                }
            },
        )
        .size_full(),
    )
}

fn resolve(locale: &Localizer, key: &str) -> String {
    locale.resolve(&sf_protocol::localization::MessageId::new(key))
}

fn quota_window_row(
    provider: &QuotaProvider,
    window: &super::QuotaWindow,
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
            super::QuotaDisplayMode::Remaining => "quota.time-left",
            super::QuotaDisplayMode::Used => "quota.elapsed",
        },
    );
    div()
        .flex()
        .flex_col()
        .gap(tokens::spacing::XS)
        .rounded(tokens::radius::CONTROL)
        .bg(colors.surface_raised)
        .px(tokens::spacing::SM)
        .py(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(tokens::spacing::SM)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .font_family("Cascadia Mono")
                                .text_size(tokens::typography::FONT_XS)
                                .line_height(tokens::typography::FONT_XS)
                                .text_color(colors.text_secondary)
                                .child(window.label),
                        )
                        .child(
                            div()
                                .font_family("Cascadia Mono")
                                .text_size(tokens::typography::FONT_SM)
                                .line_height(tokens::typography::FONT_SM)
                                .text_color(if ended {
                                    colors.text_tertiary
                                } else {
                                    colors.text_primary
                                })
                                .child(format!("{}%", provider.amount_pct(window))),
                        ),
                )
                .child(
                    div()
                        .font_family("Cascadia Mono")
                        .text_size(tokens::typography::FONT_XS)
                        .line_height(tokens::typography::FONT_XS)
                        .text_color(colors.text_tertiary)
                        .child(format!("↻ {}", format_reset_minutes(window.reset_minutes))),
                ),
        )
        .child(quota_track(
            provider,
            window,
            layer_index,
            6.0,
            tokens::radius::CONTROL,
            false,
            cx,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(tokens::typography::FONT_XS)
                .line_height(tokens::typography::FONT_XS)
                .text_color(colors.text_tertiary)
                .child(format!("{time_label} {}%", provider.time_pct(window)))
                .child(format!(
                    "{} {}",
                    pace.arrow(),
                    resolve(locale, pace.label_key())
                )),
        )
}

pub fn quota_popover(
    provider: &QuotaProvider,
    locale: &Localizer,
    on_details: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    cx: &App,
) -> Div {
    let colors = theme::colors(cx);
    let ended = provider.ended();
    let header = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(tokens::spacing::SM)
        .border_b_1()
        .border_color(colors.border_floating)
        .px(tokens::spacing::XS)
        .pb(tokens::spacing::SM)
        .child(
            div()
                .flex()
                .min_w(px(0.0))
                .flex_1()
                .items_center()
                .gap(tokens::spacing::SM)
                .child(quota_brand_mark(provider.id, ended, 14.0, cx))
                .child(
                    div()
                        .min_w(px(0.0))
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(tokens::typography::FONT_SM)
                                        .line_height(tokens::typography::LINE_HEIGHT_SM)
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(colors.text_primary)
                                        .child(provider.name()),
                                )
                                .when(ended, |row| {
                                    row.child(
                                        div()
                                            .flex_shrink_0()
                                            .rounded(tokens::radius::INSET)
                                            .bg(colors.surface_raised)
                                            .px(tokens::spacing::XS)
                                            .text_size(tokens::typography::FONT_XXS)
                                            .line_height(tokens::typography::LINE_HEIGHT_SM)
                                            .text_color(colors.text_tertiary)
                                            .child(resolve(locale, "quota.pace.ended")),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(tokens::typography::FONT_XS)
                                .line_height(tokens::typography::LINE_HEIGHT_SM)
                                .text_color(colors.text_tertiary)
                                .child(provider.plan()),
                        ),
                ),
        )
        .child(quota_rings(provider, cx));

    let windows = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .px(tokens::spacing::XS)
        .pb(tokens::spacing::XS)
        .children(
            provider
                .layers()
                .iter()
                .enumerate()
                .map(|(index, window)| quota_window_row(provider, window, index, locale, cx)),
        );

    let details_label = resolve(locale, "quota.open-details");
    let mut options = ButtonOptions::new(ButtonSize::Sm);
    options.variant = ButtonVariant::Ghost;
    options.full_width = true;
    let footer = div()
        .mt(tokens::spacing::XS)
        .border_t_1()
        .border_color(colors.border_floating)
        .child(button_with("quota-open-details", details_label, options, cx).on_click(on_details));

    div()
        .w(tokens::size::QUOTA_POPOVER_WIDTH)
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(header)
        .child(windows)
        .child(footer)
}
