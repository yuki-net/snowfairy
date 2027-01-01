use gpui::{App, Div, PathBuilder, Rgba, Stateful, canvas, div, point, prelude::*, px, relative};

use crate::view::components::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, button_with,
};
use crate::view::{theme, tokens};

use super::{QuotaProvider, QuotaProviderId, QuotaSettingsSnapshot, QuotaState, QuotaWindow};

fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..color }
}

pub fn provider_icon(id: QuotaProviderId) -> IconName {
    match id {
        QuotaProviderId::Antigravity => IconName::QuotaAntigravity,
        QuotaProviderId::Claude => IconName::QuotaClaude,
        QuotaProviderId::OpenCode => IconName::QuotaOpencode,
        QuotaProviderId::Mistral => IconName::QuotaMistral,
    }
}

pub fn quota_brand_mark(id: QuotaProviderId, muted: bool, size: f32, cx: &App) -> Div {
    let color = if muted {
        theme::colors(cx).text_tertiary
    } else {
        id.brand_color()
    };
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(provider_icon(id)).size(px(size)).color(color))
}

#[allow(clippy::too_many_arguments)]
pub fn quota_track(
    provider: &QuotaProvider,
    window: &QuotaWindow,
    layer_index: usize,
    height: f32,
    radius: gpui::Pixels,
    muted: bool,
    cx: &App,
) -> Div {
    let colors = theme::colors(cx);
    let ended = muted || window.ended();
    let fill = f32::from(provider.amount_pct(window)) / 100.0;
    let marker = f32::from(provider.time_pct(window)) / 100.0;
    let stripe_color = if ended {
        with_alpha(colors.text_disabled, 0.5)
    } else {
        with_alpha(colors.border_default, 0.6)
    };
    let stripes = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let slope = 0.7;
            let dx = height * slope;
            let mut x_top = -dx;
            while x_top < width {
                let mut y_start = 0.0_f32;
                let mut y_end = height;
                if x_top < 0.0 {
                    y_start = (-x_top / slope).max(0.0);
                }
                let top_limit = width - height * slope;
                if x_top > top_limit {
                    y_end = ((width - x_top) / slope).min(height);
                }
                if y_end > y_start {
                    let mut builder = PathBuilder::stroke(px(1.8));
                    let start = point(
                        bounds.origin.x + px(x_top + y_start * slope),
                        bounds.origin.y + px(y_start),
                    );
                    let end = point(
                        bounds.origin.x + px(x_top + y_end * slope),
                        bounds.origin.y + px(y_end),
                    );
                    builder.move_to(start);
                    builder.line_to(end);
                    if let Ok(path) = builder.build() {
                        window.paint_path(path, stripe_color);
                    }
                }
                x_top += 5.0;
            }
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .size_full();
    let mut track = div()
        .relative()
        .w_full()
        .h(px(height))
        .overflow_hidden()
        .rounded(radius)
        .bg(colors.surface_raised)
        .child(stripes);
    if !ended {
        track = track.child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .h_full()
                .w(relative(fill))
                .rounded(radius)
                .bg(provider.id.layer_color(layer_index)),
        );
        if provider.options.show_time_marker {
            track = track.child(
                div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(px(4.0))
                    .ml(px(-2.0))
                    .left(relative(marker))
                    .bg(colors.surface_canvas)
                    .child(
                        div()
                            .absolute()
                            .left(px(1.0))
                            .top_0()
                            .h_full()
                            .w(px(2.0))
                            .bg(colors.text_primary),
                    ),
            );
        }
    }
    track
}

pub fn quota_bars(provider: &QuotaProvider, ended: bool, cx: &App) -> Div {
    let layers = provider.layers();
    let height = match layers.len() {
        0 | 1 => 7.0,
        2 => 5.0,
        _ => 3.0,
    };
    div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(2.0))
        .w(px(provider.options.width as f32))
        .children(layers.iter().enumerate().map(|(index, window)| {
            quota_track(
                provider,
                window,
                index,
                height,
                tokens::radius::INSET,
                ended,
                cx,
            )
        }))
}

pub fn quota_chip(provider: &QuotaProvider, active: bool, cx: &App) -> Stateful<gpui::Div> {
    let colors = theme::colors(cx);
    let ended = provider.ended();
    let mut options = ButtonOptions::new(ButtonSize::Xs);
    options.variant = ButtonVariant::Bar;
    options.focused = active;
    let percent = provider
        .options
        .show_percent
        .then(|| provider.primary_amount_pct());
    let content = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(quota_brand_mark(provider.id, ended, 14.0, cx))
        .child(quota_bars(provider, ended, cx))
        .when_some(percent, |row, percent| {
            row.child(
                div()
                    .font_family("Cascadia Mono")
                    .text_size(tokens::typography::FONT_XS)
                    .line_height(tokens::typography::FONT_XS)
                    .text_color(if ended {
                        colors.text_tertiary
                    } else {
                        colors.text_primary
                    })
                    .child(format!("{percent}%")),
            )
        })
        .when(ended && percent.is_none(), |row| {
            row.child(
                div()
                    .font_family("Cascadia Mono")
                    .text_size(tokens::typography::FONT_XS)
                    .line_height(tokens::typography::FONT_XS)
                    .text_color(colors.text_tertiary)
                    .child("×"),
            )
        });
    button_with(
        gpui::ElementId::Name(format!("quota-chip-{}", provider.id.as_str()).into()),
        content,
        options,
        cx,
    )
}

pub fn current_quota_providers(cx: &App) -> Vec<QuotaProvider> {
    cx.try_global::<QuotaState>()
        .cloned()
        .unwrap_or_default()
        .visible_providers()
}

pub fn all_quota_providers(cx: &App) -> Vec<QuotaProvider> {
    cx.try_global::<QuotaState>()
        .cloned()
        .unwrap_or_default()
        .all_providers()
}

pub fn quota_settings(cx: &App) -> QuotaSettingsSnapshot {
    cx.try_global::<QuotaState>()
        .map(|state| state.settings.clone())
        .unwrap_or_default()
}
