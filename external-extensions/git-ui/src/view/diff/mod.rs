use ext_git_contract::GitAction;
use gpui::{App, Context, div, prelude::*, px};
use sf_ui_kit::{theme, tokens};

use super::widgets::{badge, card, muted_text, operation_button, section_title};
use super::{DIFF_PANE_BASIS, DIFF_PANE_MIN_WIDTH, MONO_FONT_FAMILY};
use crate::state::GitFeature;

mod rows;
use rows::{DiffRow, diff_rows};

impl GitFeature {
    /// 差分を行番号つきで表示し、hunkヘッダからhunk単位のStageへ到達させる。
    pub(super) fn render_diff_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let pane = div()
            .id("git-diff-pane")
            .debug_selector(|| "git-diff-pane".into())
            .flex()
            .flex_col()
            .gap(tokens::spacing::XS)
            .flex_1()
            .flex_basis(DIFF_PANE_BASIS)
            .min_w(DIFF_PANE_MIN_WIDTH)
            .min_h(px(0.0));
        let (Some(diff), Some(selection)) = (
            self.snapshot.selected_diff.clone(),
            self.snapshot.inspection.clone(),
        ) else {
            return pane.child(card(cx).child(section_title("Diff", cx)).child(muted_text(
                "変更ファイルの「Diff」を選ぶと、ここに内容を表示します",
                cx,
            )));
        };
        let target_matches = selection.repository_id.is_none() && selection.worktree == self.target;
        let pane = pane.child(
            card(cx)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(tokens::spacing::XS)
                        .child(section_title("Diff", cx))
                        .child(badge(
                            if selection.staged {
                                "Stage済み"
                            } else {
                                "未Stage"
                            },
                            colors.text_secondary,
                            colors.background_tertiary,
                        ))
                        .child(badge(
                            format!("+{}", diff.additions),
                            colors.positive_text,
                            colors.positive_background,
                        ))
                        .child(badge(
                            format!("-{}", diff.deletions),
                            colors.danger_text,
                            colors.danger_background,
                        ))
                        .when(diff.binary, |row| {
                            row.child(badge(
                                "バイナリ",
                                colors.text_secondary,
                                colors.background_tertiary,
                            ))
                        })
                        .when(!target_matches, |row| {
                            row.child(badge(
                                "別の作業対象",
                                colors.warning_text,
                                colors.warning_background,
                            ))
                        }),
                )
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .font_family(MONO_FONT_FAMILY)
                        .text_size(tokens::typography::FONT_XS)
                        .text_color(colors.text_primary)
                        .child(diff.path.clone()),
                ),
        );
        if diff.binary {
            return pane.child(muted_text("バイナリのためDiffを表示できません", cx));
        }
        if diff.patch.trim().is_empty() {
            return pane.child(muted_text("Diffはありません", cx));
        }
        let patch = std::sync::Arc::new(diff.patch.clone());
        let path = selection.path.clone();
        let staged = selection.staged;
        let mut rows = div().flex().flex_col().w_full().min_w(px(0.0));
        for row in diff_rows(&diff.patch) {
            rows = rows.child(match row {
                DiffRow::Meta { text } => diff_meta_row(text, cx).into_any_element(),
                DiffRow::Hunk { index, header } => {
                    let mut hunk = div()
                        .id(("git-hunk", index))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(tokens::spacing::XS)
                        .px(tokens::spacing::XS)
                        .py(px(1.0))
                        .rounded(tokens::radius::XS)
                        .bg(colors.background_tertiary)
                        .child(badge(
                            format!("Hunk {}", index + 1),
                            colors.info_text,
                            colors.info_background,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .font_family(MONO_FONT_FAMILY)
                                .text_size(tokens::typography::FONT_XS)
                                .text_color(colors.info_text)
                                .child(header.to_owned()),
                        );
                    if target_matches {
                        let patch = patch.clone();
                        let path = path.clone();
                        hunk = hunk.child(
                            operation_button(
                                format!("git-hunk-stage-{index}"),
                                if staged {
                                    "このHunkをUnstage"
                                } else {
                                    "このHunkをStage"
                                },
                                false,
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.execute_action(
                                        GitAction::StageHunk {
                                            path: path.clone(),
                                            staged,
                                            hunk: index,
                                            expected_patch: patch.as_ref().clone(),
                                        },
                                        window,
                                        cx,
                                    )
                                },
                            )),
                        );
                    }
                    hunk.into_any_element()
                }
                DiffRow::Line { old, new, text } => {
                    render_diff_line(old, new, text, cx).into_any_element()
                }
            });
        }
        pane.child(rows)
    }
}

/// 差分1行を、旧行番号・新行番号つきで描画する。
fn render_diff_line(old: Option<usize>, new: Option<usize>, text: &str, cx: &App) -> gpui::Div {
    let colors = theme::colors(cx);
    let color = if text.starts_with('+') {
        colors.positive_text
    } else if text.starts_with('-') {
        colors.danger_text
    } else {
        colors.text_secondary
    };
    div()
        .flex()
        .items_start()
        .w_full()
        .min_w(px(0.0))
        .font_family(MONO_FONT_FAMILY)
        .text_size(tokens::typography::FONT_XS)
        .child(diff_line_number(old, cx))
        .child(diff_line_number(new, cx))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_color(color)
                .child(text.to_owned()),
        )
}

fn diff_line_number(value: Option<usize>, cx: &App) -> gpui::Div {
    div()
        .w(px(34.0))
        .flex_shrink_0()
        .text_right()
        .text_color(theme::colors(cx).text_tertiary)
        .child(value.map(|value| value.to_string()).unwrap_or_default())
}

fn diff_meta_row(text: &str, cx: &App) -> gpui::Div {
    div()
        .w_full()
        .min_w(px(0.0))
        .font_family(MONO_FONT_FAMILY)
        .text_size(tokens::typography::FONT_XS)
        .text_color(theme::colors(cx).text_tertiary)
        .child(text.to_owned())
}
