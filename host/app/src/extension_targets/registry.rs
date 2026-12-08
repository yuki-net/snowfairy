//! 拡張が提供する Target の台帳と、Workspace ごとの選択。

use std::collections::BTreeMap;

use protocol_extension_api::v2::target::TargetDescriptor;

use super::LOCAL_TARGET_ID;

/// 台帳の 1 行。`extension` が `None` なら Host 自身のローカル実行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetEntry {
    /// 提供元の拡張 ID。ローカル実行は `None`。
    pub extension: Option<String>,
    pub target: TargetDescriptor,
}

impl TargetEntry {
    /// 選択肢として見せてよいか。停止済みの環境は一覧に残すが選択はできない。
    pub fn is_selectable(&self) -> bool {
        self.target.status.is_usable()
    }
}

/// 拡張 ID → その拡張が提供する Target。同じ拡張の再登録は置き換え。
#[derive(Default)]
pub struct TargetRegistry {
    by_extension: BTreeMap<String, Vec<TargetDescriptor>>,
}

impl TargetRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 1 拡張分のターゲットを置き換える。停止済みも含めて保持する。
    pub fn set(&mut self, extension: impl Into<String>, targets: Vec<TargetDescriptor>) {
        let extension = extension.into();
        if extension.is_empty() {
            return;
        }
        let mut seen = std::collections::BTreeSet::new();
        let targets = targets
            .into_iter()
            // 同じ拡張が同じ ID を二重に宣言しても、後勝ちで一意にする。
            .filter(|target| !target.target_id.is_empty() && seen.insert(target.target_id.clone()))
            .collect();
        self.by_extension.insert(extension, targets);
    }

    /// 接続が切れた拡張のターゲットを落とす。
    pub fn remove(&mut self, extension: &str) -> bool {
        self.by_extension.remove(extension).is_some()
    }

    /// `target_id` の提供元。ローカル実行の ID と未登録の ID は `None`。
    pub fn provider_of(&self, target_id: &str) -> Option<&str> {
        if target_id == LOCAL_TARGET_ID {
            return None;
        }
        self.by_extension.iter().find_map(|(extension, targets)| {
            targets
                .iter()
                .any(|target| target.target_id == target_id)
                .then_some(extension.as_str())
        })
    }

    /// 一覧に出す全ターゲット。拡張 ID 順で安定させる。
    pub fn entries(&self) -> Vec<TargetEntry> {
        self.by_extension
            .iter()
            .flat_map(|(extension, targets)| {
                targets.iter().map(|target| TargetEntry {
                    extension: Some(extension.clone()),
                    target: target.clone(),
                })
            })
            .collect()
    }
}

/// Workspace ごとに選択中のターゲット ID。未選択はローカル実行。
#[derive(Default)]
pub struct TargetSelection {
    by_workspace: BTreeMap<String, String>,
}

impl TargetSelection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn select(&mut self, workspace: &str, target_id: impl Into<String>) {
        self.by_workspace
            .insert(workspace.to_owned(), target_id.into());
    }

    /// 選択をローカル実行へ戻す。
    pub fn clear(&mut self, workspace: &str) {
        self.by_workspace.remove(workspace);
    }

    pub fn selected(&self, workspace: &str) -> &str {
        self.by_workspace
            .get(workspace)
            .map(String::as_str)
            .unwrap_or(LOCAL_TARGET_ID)
    }

    /// ターゲットが消えた Workspace の選択を捨てる。残すと次の実行が失敗する。
    pub fn prune(&mut self, target_exists: impl Fn(&str) -> bool) {
        self.by_workspace
            .retain(|_, target_id| target_is_kept(target_id, &target_exists));
    }
}

fn target_is_kept(target_id: &str, target_exists: &impl Fn(&str) -> bool) -> bool {
    target_id == LOCAL_TARGET_ID || target_exists(target_id)
}
