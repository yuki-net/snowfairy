use gpui::{Pixels, div, prelude::*};

use crate::{view::theme, view::tokens};

/// タブの有無によらない、通常PanelとInspector共通のアイランド。
pub fn panel_surface(cx: &gpui::App) -> gpui::Div {
    surface(SurfaceVariant::Panel, cx)
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .min_w(gpui::px(0.))
        .min_h(gpui::px(0.))
        .overflow_hidden()
}

/// Panel本文の左右余白を常時確保する共通定義。
/// Panel本文のScroll container自身へ適用し、内容の幅を制限しない。
/// Featureは左右paddingを個別に付けず、この内側へ描画する。
pub fn panel_content(body: gpui::Div) -> gpui::Div {
    body.px(tokens::size::PANEL_INSET)
}

/// Panel本文の内側余白。ドキュメントは左だけ、ターミナルは全面に描く。
pub fn panel_content_with(body: gpui::Div, left: Pixels, right: Pixels) -> gpui::Div {
    body.pl(left).pr(right)
}

pub fn panel_header() -> gpui::Div {
    div()
        .h(tokens::size::PANEL_HEADER_HEIGHT)
        .p(tokens::size::PANEL_INSET)
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(tokens::spacing::XS)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceVariant {
    Menu,
    Panel,
    Popover,
    Control,
    Toast,
}

pub fn surface(variant: SurfaceVariant, cx: &gpui::App) -> gpui::Div {
    let colors = theme::colors(cx);
    let mut surface = div().bg(match variant {
        SurfaceVariant::Menu | SurfaceVariant::Popover | SurfaceVariant::Toast => {
            colors.surface_floating
        }
        SurfaceVariant::Panel => colors.surface_panel,
        SurfaceVariant::Control => colors.surface_floating,
    });

    surface = match variant {
        SurfaceVariant::Menu | SurfaceVariant::Popover | SurfaceVariant::Toast => surface
            .rounded(tokens::radius::MENU)
            .border_1()
            .border_color(colors.border_floating)
            .when(variant == SurfaceVariant::Menu, |surface| {
                surface.shadow(vec![
                    gpui::BoxShadow {
                        color: gpui::rgba(0x00000066).into(),
                        offset: gpui::point(gpui::px(0.), gpui::px(8.)),
                        blur_radius: gpui::px(24.),
                        spread_radius: gpui::px(0.),
                        #[cfg(target_family = "wasm")]
                        inset: false,
                    },
                    gpui::BoxShadow {
                        color: gpui::rgba(0x00000040).into(),
                        offset: gpui::point(gpui::px(0.), gpui::px(2.)),
                        blur_radius: gpui::px(6.),
                        spread_radius: gpui::px(0.),
                        #[cfg(target_family = "wasm")]
                        inset: false,
                    },
                ])
            })
            .when(variant == SurfaceVariant::Popover, |surface| {
                surface.shadow(vec![gpui::BoxShadow {
                    color: colors.shadow_menu.into(),
                    offset: gpui::point(gpui::px(0.), gpui::px(12.)),
                    blur_radius: gpui::px(28.),
                    spread_radius: gpui::px(0.),
                    #[cfg(target_family = "wasm")]
                    inset: false,
                }])
            }),
        SurfaceVariant::Panel => surface.rounded(tokens::radius::SURFACE),
        SurfaceVariant::Control => surface
            .rounded(tokens::radius::CONTROL)
            .border_1()
            .border_color(colors.border_default),
    };

    surface.text_color(colors.text_primary).when(
        matches!(variant, SurfaceVariant::Control),
        |surface| {
            surface.hover(|style| {
                style
                    .bg(colors.surface_hover)
                    .text_color(colors.text_primary)
            })
        },
    )
}
