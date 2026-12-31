use super::*;
use gpui::ElementId;
use sf_ui_kit::components::{
    ButtonOptions, ButtonSize, ButtonVariant, Icon, IconName, SurfaceVariant, button_with, surface,
};
use sf_ui_kit::{theme, tokens};
const SLOT_RIGHTS: [f32; 3] = [55.0, 29.0, 3.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewOption {
    Source,
    Preview,
    Split,
}

impl ViewOption {
    const ALL: [Self; 3] = [Self::Source, Self::Preview, Self::Split];

    fn mode(self) -> MarkdownViewMode {
        match self {
            Self::Source => MarkdownViewMode::Source,
            Self::Preview => MarkdownViewMode::Preview,
            Self::Split => MarkdownViewMode::Split,
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Source => IconName::PreviewSource,
            Self::Preview => IconName::PreviewImage,
            Self::Split => IconName::PreviewSplit,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Source => "Show Source",
            Self::Preview => "Show Preview",
            Self::Split => "Show Preview on the Right",
        }
    }

    fn shortcut(self) -> Option<&'static str> {
        (self == Self::Split).then_some("Alt+P")
    }
}

impl Editor {
    pub(super) fn render_markdown_controls(
        &mut self,
        mode: MarkdownViewMode,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let colors = theme::colors(cx);
        let hovered = self.markdown_controls_hovered || self.markdown_hovered_option.is_some();
        let surface_width = if hovered {
            tokens::size::MARKDOWN_CONTROLS_HOVER_WIDTH
        } else {
            tokens::size::MARKDOWN_CONTROLS_WIDTH
        };
        let shadow = vec![gpui::BoxShadow {
            color: colors.shadow_menu.into(),
            offset: gpui::point(px(0.0), px(12.0)),
            blur_radius: px(28.0),
            spread_radius: px(0.0),
            #[cfg(target_family = "wasm")]
            inset: false,
        }];
        let ordered = ViewOption::ALL
            .into_iter()
            .filter(|option| option.mode() != mode)
            .chain(
                ViewOption::ALL
                    .into_iter()
                    .filter(|option| option.mode() == mode),
            )
            .collect::<Vec<_>>();
        let mut buttons = div();
        for (index, option) in ordered.into_iter().enumerate() {
            let selected = option.mode() == mode;
            if !hovered && !selected {
                continue;
            }
            let right = if hovered {
                SLOT_RIGHTS[index]
            } else {
                SLOT_RIGHTS[2]
            };
            let mut options = ButtonOptions::new(ButtonSize::Xs);
            options.variant = ButtonVariant::Ghost;
            options.icon_only = true;
            options.selected = selected;
            let button = button_with(
                ElementId::Name(format!("markdown-view-{:?}", option).into()),
                Icon::new(option.icon()).size(px(14.0)).color(if selected {
                    colors.text_primary
                } else {
                    colors.text_secondary
                }),
                options,
                cx,
            )
            .debug_selector(move || format!("markdown-view-{:?}", option))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.markdown_hovered_option = None;
                let next = if option == ViewOption::Split {
                    if this.markdown_mode() == MarkdownViewMode::Split {
                        MarkdownViewMode::Source
                    } else {
                        MarkdownViewMode::Split
                    }
                } else {
                    option.mode()
                };
                this.set_markdown_mode(next, cx);
            }))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let next = if *hovered {
                    Some(option.mode())
                } else if this.markdown_hovered_option == Some(option.mode()) {
                    None
                } else {
                    this.markdown_hovered_option
                };
                if this.markdown_hovered_option != next {
                    this.markdown_hovered_option = next;
                    cx.notify();
                }
            }));
            buttons = buttons.child(
                div()
                    .absolute()
                    .top(px(3.0))
                    .right(px(right))
                    .w(px(24.0))
                    .h(px(22.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(button),
            );
        }
        let tooltip = self.markdown_hovered_option.map(|hovered_mode| {
            let option = ViewOption::ALL
                .into_iter()
                .find(|option| option.mode() == hovered_mode)
                .unwrap_or(ViewOption::Split);
            surface(SurfaceVariant::Popover, cx)
                .absolute()
                .top_full()
                .right(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(tokens::spacing::SM)
                .py(tokens::spacing::XS)
                .text_size(tokens::typography::FONT_SM)
                .line_height(tokens::typography::LINE_HEIGHT_SM)
                .whitespace_nowrap()
                .text_color(colors.text_primary)
                .child(option.label())
                .when_some(option.shortcut(), |tip, shortcut| {
                    tip.child(div().text_color(colors.text_secondary).child(shortcut))
                })
        });
        div()
            .id("markdown-view-controls")
            .debug_selector(|| "markdown-view-controls".into())
            .absolute()
            .top_0()
            .right_0()
            .p(tokens::spacing::SM)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if this.markdown_controls_hovered != *hovered {
                    this.markdown_controls_hovered = *hovered;
                    if !*hovered {
                        this.markdown_hovered_option = None;
                    }
                    cx.notify();
                }
            }))
            .child(
                div()
                    .relative()
                    .h(px(28.0))
                    .w(tokens::size::MARKDOWN_CONTROLS_HOVER_WIDTH)
                    .child(
                        div()
                            .id("markdown-view-surface")
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .w(surface_width)
                            .rounded(tokens::radius::CONTROL)
                            .border_1()
                            .border_color(colors.border_default)
                            .bg(colors.surface_panel)
                            .shadow(shadow),
                    )
                    .child(buttons),
            )
            .children(tooltip)
    }
}
