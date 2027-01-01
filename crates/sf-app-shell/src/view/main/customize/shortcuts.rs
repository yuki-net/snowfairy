use super::*;

impl Shell {
    /// 登録済みコマンドからカスタムショートカットの候補を集める。
    pub(super) fn shortcut_candidates(
        &self,
    ) -> Vec<(
        String,
        sf_protocol::extension_ui::MessageId,
        Option<String>,
        sf_protocol::extension_ui::CommandId,
        sf_protocol::extension_ui::IconId,
    )> {
        let mut candidates = Vec::new();
        for command in declaration::BUILTIN_COMMANDS {
            if matches!(
                command.id,
                id::COMMAND_CYCLE_TAB_DISPLAY
                    | id::COMMAND_TOGGLE_SIDEBAR_COLUMNS
                    | id::COMMAND_OPEN_EXTENSIONS
            ) {
                continue;
            }
            let declaration = command.declaration();
            candidates.push((
                self.t(declaration.label.as_str()),
                declaration.label,
                None,
                declaration.id,
                declaration.icon,
            ));
        }
        for contribution in self
            .feature_registry
            .contributions(sf_protocol::extension_ui::UiSlot::CommandPalette)
        {
            if let Some(command) = contribution.command.clone() {
                let label = self.locale.resolve(&contribution.title);
                // 組み込みコマンドはコア Localizer に追従させる。拡張由来だけ解決結果を持つ。
                let resolved = declaration::find_command(command.as_str())
                    .is_none()
                    .then(|| label.clone());
                candidates.push((
                    label,
                    contribution.title.clone(),
                    resolved,
                    command,
                    contribution.icon.clone(),
                ));
            }
        }
        for (view, command) in self.feature_registry.view_open_commands() {
            if let Some(declaration) = self.feature_registry.declaration(view) {
                let label = self.contribution_title(declaration);
                // 拡張 View だけ作成時の解決結果を保持し、組み込み View はコアで解決する。
                let resolved = (self.extension_view_titles.contains_key(view)
                    || !view.as_str().starts_with("snowfairy.view."))
                .then(|| label.clone());
                candidates.push((
                    label,
                    declaration.title.clone(),
                    resolved,
                    command.clone(),
                    declaration.icon.clone(),
                ));
            }
        }
        let mut seen = std::collections::HashSet::new();
        candidates.retain(|(_, _, _, command, _)| seen.insert(command.as_str().to_owned()));
        candidates.sort_by(|a, b| a.0.cmp(&b.0));
        candidates
    }
}
