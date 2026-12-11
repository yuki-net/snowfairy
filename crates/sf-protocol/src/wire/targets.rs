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

use crate::wire::WorkspaceId;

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

/// 実行ターゲットの作成要求。`kind` は拡張が決める種別名。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsCreateRequest {
    pub workspace_id: WorkspaceId,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// 作成の応答。作ったターゲット 1 件を返す（選択は変えない）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsCreateResponse {
    pub workspace_id: WorkspaceId,
    pub target: WorkspaceTarget,
}

/// 実行ターゲットの破棄要求。終了した環境の回収に使う。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsDestroyRequest {
    pub workspace_id: WorkspaceId,
    pub target_id: String,
}

/// 破棄の応答。選択が消えた場合はローカル実行へ戻っている。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsDestroyResponse {
    pub workspace_id: WorkspaceId,
}

/// 選択中ターゲットのファイル読み取り要求。`path` はターゲット root からの相対 path。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsFsReadRequest {
    pub workspace_id: WorkspaceId,
    pub path: String,
}

/// 読み取りの応答。中身は base64。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsFsReadResponse {
    pub workspace_id: WorkspaceId,
    pub path: String,
    pub bytes_base64: String,
}

/// 選択中ターゲットへのファイル書き込み要求。中身は base64。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsFsWriteRequest {
    pub workspace_id: WorkspaceId,
    pub path: String,
    pub bytes_base64: String,
}

/// 書き込みの応答。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsFsWriteResponse {
    pub workspace_id: WorkspaceId,
}

/// 選択中ターゲットが開いた port の取得要求。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsPortsRequest {
    pub workspace_id: WorkspaceId,
}

/// 1 つの公開 port。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetPort {
    pub port: u16,
    pub protocol: String,
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// port 一覧の応答。ローカル実行は公開 port を持たない。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsPortsResponse {
    pub workspace_id: WorkspaceId,
    #[serde(default)]
    pub ports: Vec<WorkspaceTargetPort>,
}

/// 選択中ターゲットでのコマンド開始要求。`cwd` はターゲット root からの相対 path。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsExecStartRequest {
    pub workspace_id: WorkspaceId,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

/// 開始の応答。以後の参照はこの `exec_id` で行う。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsExecStartResponse {
    pub workspace_id: WorkspaceId,
    pub exec_id: String,
}

/// 実行の出力取得要求。`offset` から `max_bytes` までを返す。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsExecPollRequest {
    pub workspace_id: WorkspaceId,
    pub exec_id: String,
    pub offset: u64,
    pub max_bytes: u32,
}

/// 出力の応答。`next` が次の読み取り位置。`exited` が入っていれば終了している。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsExecPollResponse {
    pub workspace_id: WorkspaceId,
    pub exec_id: String,
    pub data_base64: String,
    pub next: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exited: Option<i32>,
}

/// 実行の取り消し要求。終了の回収も兼ねる。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsExecCancelRequest {
    pub workspace_id: WorkspaceId,
    pub exec_id: String,
}

/// 取り消しの応答。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTargetsExecCancelResponse {
    pub workspace_id: WorkspaceId,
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

    /// 追加の操作要求は共通 envelope を往復する。
    #[test]
    fn target_operations_round_trip_through_json() {
        let workspace_id = WorkspaceId::try_new("workspace-1").unwrap();
        let create = WorkspaceTargetsCreateRequest {
            workspace_id: workspace_id.clone(),
            kind: "sandbox".to_owned(),
            label: None,
        };
        assert_eq!(
            serde_json::from_str::<WorkspaceTargetsCreateRequest>(
                &serde_json::to_string(&create).unwrap()
            )
            .unwrap(),
            create
        );
        let poll = WorkspaceTargetsExecPollRequest {
            workspace_id: workspace_id.clone(),
            exec_id: "x1".to_owned(),
            offset: 0,
            max_bytes: 1024,
        };
        let encoded = serde_json::to_string(&poll).unwrap();
        assert_eq!(
            serde_json::from_str::<WorkspaceTargetsExecPollRequest>(&encoded).unwrap(),
            poll
        );
        let response = WorkspaceTargetsExecPollResponse {
            workspace_id,
            exec_id: "x1".to_owned(),
            data_base64: "aGk=".to_owned(),
            next: 2,
            exited: None,
        };
        // 終了していない実行は `exited` を載せない。
        assert!(!serde_json::to_string(&response).unwrap().contains("exited"));
        assert_eq!(
            serde_json::from_str::<WorkspaceTargetsExecPollResponse>(
                &serde_json::to_string(&response).unwrap()
            )
            .unwrap(),
            response
        );
    }
}
