//! 実行ターゲットの一覧と選択。
//!
//! Host は実行ターゲットを 2 種類持つ。Host 自身のローカル実行と、v2 拡張が
//! `sf.target.*` で提供するターゲットである。Client はこの要求で一覧を得て、
//! Workspace ごとに 1 つ選ぶ。選んだターゲットは、その Workspace の Terminal など
//! 実行を伴う操作の行き先になる。
//!
//! 一覧は `workspace.sync`、選択は `workspace.workbench.write` を要求する。どちらも
//! Workspace 限定の接続へ付与される既存の capability で、選択は Workspace ごとの
//! 状態を書き換える操作として扱う（新しい capability を増やさない）。

use serde::{Deserialize, Serialize};

use crate::WorkspaceId;

/// 実行ターゲットの状態。`sf.target.*` の `status` と同じ語彙。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceTargetStatus {
    Starting,
    Ready,
    Stopped,
    Failed,
}

impl WorkspaceTargetStatus {
    /// 実行を受け付けられる状態か。
    pub fn is_usable(self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// 1 つの実行ターゲット。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTarget {
    /// 安定 ID。`local` は Host 自身のローカル実行。
    pub id: String,
    pub label: String,
    /// 種別名。ローカル実行は `local`。
    pub kind: String,
    pub status: WorkspaceTargetStatus,
    /// 提供元の拡張 ID。ローカル実行は `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    /// 要求元の Workspace が選んでいるターゲットか。
    pub selected: bool,
}

/// 一覧の要求。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsListRequest {
    pub workspace_id: WorkspaceId,
}

/// 選択の要求。`target_id` は一覧に現れる ID に限る。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsSelectRequest {
    pub workspace_id: WorkspaceId,
    pub target_id: String,
}

/// 一覧と選択の応答。選択後は選び直した一覧をそのまま返し、Client が 2 度
/// 問い合わせなくて済むようにする。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsResponse {
    pub workspace_id: WorkspaceId,
    pub targets: Vec<WorkspaceTarget>,
}

impl WorkspaceTargetsResponse {
    /// 選択中のターゲット ID。
    pub fn selected(&self) -> Option<&str> {
        self.targets
            .iter()
            .find(|target| target.selected)
            .map(|target| target.id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_round_trips_and_marks_the_selection() {
        let response = WorkspaceTargetsResponse {
            workspace_id: WorkspaceId::try_new("workspace-1").unwrap(),
            targets: vec![
                WorkspaceTarget {
                    id: "local".to_owned(),
                    label: "local".to_owned(),
                    kind: "local".to_owned(),
                    status: WorkspaceTargetStatus::Ready,
                    extension: None,
                    selected: false,
                },
                WorkspaceTarget {
                    id: "sandbox-1".to_owned(),
                    label: "sandbox".to_owned(),
                    kind: "sandbox".to_owned(),
                    status: WorkspaceTargetStatus::Starting,
                    extension: Some("dev.example.sandbox".to_owned()),
                    selected: true,
                },
            ],
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(
            !json.contains("\"extension\":null"),
            "ローカル実行は拡張を持たない"
        );
        assert_eq!(
            serde_json::from_str::<WorkspaceTargetsResponse>(&json).unwrap(),
            response
        );
        assert_eq!(response.selected(), Some("sandbox-1"));
    }

    /// 停止中のターゲットは一覧には残るが、選択肢としては使えない。
    #[test]
    fn only_ready_targets_are_usable() {
        assert!(WorkspaceTargetStatus::Ready.is_usable());
        assert!(!WorkspaceTargetStatus::Starting.is_usable());
        assert!(!WorkspaceTargetStatus::Stopped.is_usable());
        assert!(!WorkspaceTargetStatus::Failed.is_usable());
        assert_eq!(
            serde_json::to_string(&WorkspaceTargetStatus::Stopped).unwrap(),
            "\"stopped\""
        );
    }
}
