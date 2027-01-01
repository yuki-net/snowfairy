use super::*;
use sf_ui_kit::components::{FileIcon, Icon, IconName, ListRowSize, list_row};
use sf_ui_kit::tokens;

impl FilesFeature {
    pub(super) fn render_files_content(&self, cx: &mut Context<Self>) -> gpui::Div {
        let workspace_name = self.workspace_name.clone();
        let scope_focused =
            sf_ui_kit::focus_scope::is_view_focused(crate::view::features::id::VIEW_FILES, cx);

        let selected_path = match &self.selection {
            Some(FilesSelection::File(path)) => Some(path.clone()),
            Some(FilesSelection::Root) => None,
            None => self.active_path.clone(),
        };
        let root_selected = matches!(self.selection, Some(FilesSelection::Root));

        let mut content = div().id("files-scroll").flex().flex_col().flex_1().child(
            list_row(
                ("workspace-root", 0usize),
                ListRowSize::Tree,
                root_selected,
                root_selected && scope_focused,
                0,
                cx,
            )
            .debug_selector(|| "files-workspace-row".into())
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .on_click(cx.listener(|this, _, _, cx| {
                this.selection = Some(FilesSelection::Root);
                cx.notify();
            }))
            .child(div().min_w(px(0.0)).truncate().child(workspace_name)),
        );

        for (index, file_row) in self.files.iter().enumerate() {
            let entry = &file_row.entry;
            let path = entry.path.clone();
            let is_file = entry.kind == sf_protocol::workspace::FileEntryKind::File;
            let is_selected_file = is_file && selected_path.as_deref() == Some(path.as_path());
            let selected_focused = is_selected_file && scope_focused;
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

            let row = list_row(
                ("workspace-entry", index),
                ListRowSize::Tree,
                is_selected_file,
                selected_focused,
                entry.depth,
                cx,
            )
            .child(
                div()
                    .size(px(14.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(is_file, |slot| {
                        slot.child(FileIcon::new(file_info.icon).size(px(14.0)))
                    })
                    .when(!is_file, |slot| {
                        slot.child(
                            Icon::new(if file_row.expanded {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .size(tokens::size::ICON_SM)
                            .color(theme::colors(cx).text_secondary),
                        )
                    }),
            )
            .child(div().min_w(px(0.0)).truncate().child(label));

            content = if is_file {
                let selected_now = is_selected_file;
                content.child(row.on_click(cx.listener(
                    move |this, event: &gpui::ClickEvent, _, cx| {
                        let open = selected_now || event.click_count() >= 2;
                        if open {
                            this.selection = None;
                            cx.emit(UiCommand::OpenPath(file_path.clone()));
                        } else {
                            this.selection = Some(FilesSelection::File(file_path.clone()));
                        }
                        cx.notify();
                    },
                )))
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
