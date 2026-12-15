impl DesktopRoot {
    /// Dispatches root commands, ignoring them while closing.
    /// Workspace switches are rejected with a status message while detached windows exist.
    pub(crate) fn command(
        &mut self,
        command: UiCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.group.read(cx).closing {
            return;
        }
        if self.group.read(cx).synchronization_required
            && !matches!(
                command,
                UiCommand::CloseWindow | UiCommand::CloseDocument(_) | UiCommand::Copy
            )
        {
            self.set_status(
                "状態を再確認するため、もう一度CloseまたはQuitを実行してください".into(),
                cx,
            );
            return;
        }
        if self.group.read(cx).members.len() > 1
            && matches!(
                command,
                UiCommand::OpenWorkspace | UiCommand::OpenRecent(_) | UiCommand::CloseWorkspace
            )
        {
            self.set_status(
                "別Windowのタブを閉じるか再ドックしてからWorkspaceを切り替えてください".into(),
                cx,
            );
            return;
        }
        if matches!(
            command,
            UiCommand::OpenWorkspace | UiCommand::OpenRecent(_) | UiCommand::CloseWorkspace
        ) {
            let view = self.persisted_view(cx);
            self.editor.update(cx, |editor, cx| {
                editor.submit(
                    false,
                    move |client| {
                        client.persist_view(view)?;
                        if matches!(command, UiCommand::CloseWorkspace) {
                            client.close_session_view();
                            return client
                                .conversation
                                .close_workspace(&mut client.editor)
                                .map_err(|error| error.to_string());
                        }
                        let path = match command {
                            UiCommand::OpenRecent(path) => Some(path),
                            _ => client.choose_workspace_path(),
                        };
                        if let Some(path) = path {
                            client
                                .conversation
                                .open_project(&mut client.editor, path)
                                .map_err(|error| error.to_string())?;
                            // Workspace を開いた直後に共有 snapshot を取り込み、
                            // 同じ Workspace を開いている別 Client のタブ構成へ合わせる。
                            if let Err(error) = client.apply_session_view() {
                                eprintln!("Workspace view を取得できません: {error}");
                            }
                        }
                        Ok(())
                    },
                    cx,
                )
            });
            return;
        }
        if let Some(root) = self.remote_path_scope(cx) {
            let request = match &command {
                UiCommand::OpenFile => Some(PathRequest::Open(root)),
                UiCommand::SaveAs => self
                    .editor
                    .read(cx)
                    .document_id()
                    .map(|id| PathRequest::Save(root, id)),
                UiCommand::Save if self.editor.read(cx).document().path().is_none() => self
                    .editor
                    .read(cx)
                    .document_id()
                    .map(|id| PathRequest::Save(root, id)),
                _ => None,
            };
            if let Some(request) = request {
                let (title, suggested) = match &request {
                    PathRequest::Open(_) => ("Hostのファイルを開く", String::new()),
                    PathRequest::Save(_, _) => (
                        "Hostに名前を付けて保存",
                        self.editor
                            .read(cx)
                            .document()
                            .path()
                            .and_then(|path| path.file_name())
                            .and_then(|name| name.to_str())
                            .unwrap_or("new-file.txt")
                            .to_owned(),
                    ),
                    PathRequest::CloseSave(_) => unreachable!(),
                };
                self.show_path_request(request, title, &suggested, window, cx);
                return;
            }
        }
        self.dispatch(command, window, cx);
    }
}

include!("command_dispatch.rs");
