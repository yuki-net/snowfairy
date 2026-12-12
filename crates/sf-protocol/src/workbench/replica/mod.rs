//! 通信方式に依存しない作業状態の競合管理。

use crate::workbench::{ConversationViewState, VersionedViewState, WorkbenchUpdate};

#[derive(Default)]
pub struct WorkbenchReplica {
    confirmed: Option<VersionedViewState>,
    pending: Option<ConversationViewState>,
    conflict: Option<VersionedViewState>,
    explicit_resends: u32,
}

/// 送信意図。「明示的な表示変更」はローカルの最新変更を最新revisionで再送し、
/// 「バックグラウンドの自動保存」はリモートのレイアウトを採用して共有文書状態だけを載せ直す。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkbenchSaveIntent {
    Explicit,
    Autosave,
}

/// 明示的操作の競合時に自動再送する上限回数。無限ループを防ぎ、
/// 上限超過時はリモート採用で収束させる。
pub const MAX_EXPLICIT_RESENDS: u32 = 3;

/// 明示的競合の解決結果。再送できる場合は次の書き込み計画を返し、
/// 上限超過時はリモート採用済みとして再送しない。
pub enum ExplicitResolution {
    Resend(WorkbenchWritePlan),
    Adopted(VersionedViewState),
}

pub enum WorkbenchWritePlan {
    Update {
        revision: u64,
        view: ConversationViewState,
    },
    Conflict(VersionedViewState),
}

impl WorkbenchReplica {
    pub fn pending(&self) -> Option<&ConversationViewState> {
        self.pending.as_ref()
    }
    pub fn confirmed(&self) -> Option<&VersionedViewState> {
        self.confirmed.as_ref()
    }
    pub fn conflict(&self) -> Option<&VersionedViewState> {
        self.conflict.as_ref()
    }

    pub fn ensure_can_open(&self) -> Result<(), String> {
        if self.pending.is_some() {
            Err("未確定のWorkbench変更があります".into())
        } else {
            Ok(())
        }
    }

    pub fn open(&mut self, snapshot: VersionedViewState) -> Result<(), String> {
        self.ensure_can_open()?;
        if !snapshot.is_consistent() {
            return Err("HostのWorkbench状態が不正です".into());
        }
        self.confirmed = Some(snapshot);
        self.conflict = None;
        self.explicit_resends = 0;
        Ok(())
    }

    pub fn refresh(
        &mut self,
        snapshot: VersionedViewState,
    ) -> Result<Option<VersionedViewState>, String> {
        if !snapshot.is_consistent() {
            return Err("HostのWorkbench状態が不正です".into());
        }
        if self.confirmed.is_none() && self.conflict.is_none() {
            let has_pending = self.pending.is_some();
            self.confirmed = Some(snapshot.clone());
            if has_pending {
                self.conflict = Some(snapshot.clone());
            }
            return Ok(Some(snapshot));
        }
        let previous = self
            .conflict
            .as_ref()
            .or(self.confirmed.as_ref())
            .ok_or("Workbenchが初期化されていません")?;
        if snapshot.revision < previous.revision
            || (snapshot.revision == previous.revision && snapshot != *previous)
        {
            return Err("HostのWorkbench状態が以前のrevisionと一致しません".into());
        }
        if snapshot.revision == previous.revision {
            return Ok(None);
        }
        // 応答だけが失われた場合、Hostの正本が未確定値と一致すれば変更は残っている。
        if self.pending.as_ref() == snapshot.view.as_ref()
            && self.pending.is_some()
            && self
                .confirmed
                .as_ref()
                .and_then(|state| state.revision.checked_add(1))
                == Some(snapshot.revision)
        {
            self.confirmed = Some(snapshot.clone());
            self.pending = None;
            self.conflict = None;
            return Ok(Some(snapshot));
        }
        if self.pending.is_some() {
            self.conflict = Some(snapshot);
            return Ok(None);
        }
        self.confirmed = Some(snapshot.clone());
        self.conflict = None;
        Ok(Some(snapshot))
    }

    pub fn stage(&mut self, view: ConversationViewState) -> Result<WorkbenchWritePlan, String> {
        let revision = self
            .confirmed
            .as_ref()
            .ok_or("Workbenchが初期化されていません")?
            .revision;
        self.pending = Some(view.clone());
        if let Some(current) = self.conflict.clone() {
            return Ok(WorkbenchWritePlan::Conflict(current));
        }
        Ok(WorkbenchWritePlan::Update { revision, view })
    }

    pub fn finish(&mut self, result: WorkbenchUpdate) -> Result<WorkbenchUpdate, String> {
        let confirmed = self
            .confirmed
            .as_ref()
            .ok_or("Workbenchが初期化されていません")?;
        let pending = self
            .pending
            .as_ref()
            .ok_or("未確定のWorkbench変更がありません")?;
        match &result {
            WorkbenchUpdate::Updated(snapshot) | WorkbenchUpdate::Conflict(snapshot)
                if !snapshot.is_consistent() =>
            {
                return Err("HostのWorkbench状態が不正です".into());
            }
            WorkbenchUpdate::Updated(snapshot)
                if confirmed.revision.checked_add(1) != Some(snapshot.revision)
                    || snapshot.view.as_ref() != Some(pending) =>
            {
                return Err("HostのWorkbench更新応答が不正です".into());
            }
            WorkbenchUpdate::Conflict(snapshot) if snapshot.revision <= confirmed.revision => {
                return Err("HostのWorkbench競合応答が不正です".into());
            }
            _ => {}
        }
        Ok(match result {
            WorkbenchUpdate::Updated(snapshot) => {
                self.confirmed = Some(snapshot.clone());
                self.pending = None;
                self.conflict = None;
                self.explicit_resends = 0;
                WorkbenchUpdate::Updated(snapshot)
            }
            WorkbenchUpdate::Conflict(snapshot) => {
                self.conflict = Some(snapshot.clone());
                WorkbenchUpdate::Conflict(snapshot)
            }
        })
    }

    pub fn accept_remote(&mut self) -> Result<VersionedViewState, String> {
        let current = self.conflict.take().ok_or("解決する競合がありません")?;
        self.confirmed = Some(current.clone());
        self.pending = None;
        self.explicit_resends = 0;
        Ok(current)
    }

    pub fn prepare_retry(&mut self) -> Result<ConversationViewState, String> {
        let current = self.conflict.clone().ok_or("解決する競合がありません")?;
        let pending = self
            .pending
            .clone()
            .ok_or("未確定のWorkbench変更がありません")?;
        self.conflict = None;
        self.confirmed = Some(current);
        Ok(pending)
    }

    /// 明示的な表示変更の競合を自動収束させる。上限回数まではローカルの
    /// 最新変更を最新revision基準で再送し、上限超過時はリモート採用で収束させる。
    pub fn resolve_explicit_conflict(&mut self) -> Result<ExplicitResolution, String> {
        if self.conflict.is_none() {
            return Err("解決する競合がありません".into());
        }
        if self.explicit_resends >= MAX_EXPLICIT_RESENDS {
            let adopted = self.accept_remote()?;
            return Ok(ExplicitResolution::Adopted(adopted));
        }
        let pending = self.prepare_retry()?;
        self.explicit_resends = self.explicit_resends.saturating_add(1);
        let plan = self.stage(pending)?;
        Ok(ExplicitResolution::Resend(plan))
    }

    /// バックグラウンド自動保存の競合を自動収束させる。リモートのレイアウトを
    /// 採用し、自クライアントの共有文書状態だけを載せ直す（#418 の巻き戻し防止を維持）。
    /// 再送が不要な場合は `None` の計画を返し、送信せず収束したことにする。
    pub fn resolve_autosave_conflict(&mut self) -> Result<Option<WorkbenchWritePlan>, String> {
        let remote = self.conflict.clone().ok_or("解決する競合がありません")?;
        let pending = self
            .pending
            .clone()
            .ok_or("未確定のWorkbench変更がありません")?;
        let workspace = pending.workspace.clone();
        let adopted = self.accept_remote()?;
        let Some(remote_view) = adopted.view.as_ref() else {
            return Ok(None);
        };
        let Some(workspace) = workspace else {
            return Ok(None);
        };
        let _ = remote;
        let recomposed = ConversationViewState {
            layout: remote_view.layout.clone(),
            show_panel_controls: remote_view.show_panel_controls,
            workbench: remote_view.workbench.clone(),
            workspace: Some(workspace),
        };
        // 載せ直しても確定値と同一なら revision を進めない。
        if Some(&recomposed) == adopted.view.as_ref() {
            return Ok(None);
        }
        let plan = self.stage(recomposed)?;
        Ok(Some(plan))
    }
}

#[cfg(test)]
mod tests;
