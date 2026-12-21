use super::*;
use sf_ui_kit::components::{FileIcon, Icon, IconName, selectable_row};
use sf_ui_kit::tokens;

impl FilesFeature {
    pub(super) fn render_files_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let workspace_name = self.workspace_name.clone();

        let active_path = self.active_path.as_deref();

        let mut content = div()
            .id("files-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .py(tokens::spacing::XS)
            .child(
                div()
                    .h(px(30.0))
                    .px(tokens::spacing::XS)
                    .rounded(tokens::radius::CONTROL)
                    .flex()
                    .items_center()
                    .bg(theme::colors(cx).button_background_selected)
                    .text_size(tokens::typography::FONT_SM)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::colors(cx).text_primary)
                    .child(workspace_name),
            );

        for (index, file_row) in self.files.iter().enumerate() {
            let entry = &file_row.entry;
            let path = entry.path.clone();
            let is_file = entry.kind == sf_protocol::workspace::FileEntryKind::File;
            let is_selected_file =
                is_file && active_path.map(|p| p == path.as_path()).unwrap_or(false);
            let file_info = crate::view::features::file_tree::display_info(
                &entry.path,
                entry.kind,
                &self.languages,
            );
            let label = entry
                .relative_path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| entry.relative_path.display().to_string());
            let directory_path = entry.relative_path.clone();
            let file_path = path.clone();

            let row = selectable_row(("workspace-entry", index), is_selected_file, cx)
                .h(px(27.0))
                .flex_shrink_0()
                .pl(px(6.0 + entry.depth as f32 * 16.0))
                .pr(tokens::spacing::XS)
                .flex()
                .items_center()
                .gap(tokens::spacing::XS)
                .text_size(tokens::typography::FONT_SM)
                .text_color(theme::colors(cx).text_primary)
                .child(
                    div()
                        .size(px(16.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(is_file, |slot| {
                            slot.child(FileIcon::new(file_info.icon).size(px(16.0)))
                        })
                        .when(!is_file, |slot| {
                            slot.child(
                                Icon::new(if file_row.expanded {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .size(px(14.0)),
                            )
                        }),
                )
                .child(div().whitespace_nowrap().child(label));

            content = if is_file {
                content.child(row.on_click(cx.listener(move |_, _, window, cx| {
                    cx.emit(UiCommand::OpenPath(file_path.clone()));
                    let _ = window;
                    cx.notify();
                })))
            } else {
                // 展開も折りたたみも core（EditorSession）が判断する。
                content.child(row.on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(UiCommand::ToggleDirectory(directory_path.clone()));
                    cx.notify();
                })))
            };
        }

        div().flex().flex_1().min_h(px(0.0)).child(content)
    }
}
