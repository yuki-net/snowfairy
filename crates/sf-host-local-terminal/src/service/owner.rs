use super::*;

impl TerminalService {
    pub fn terminate(
        &self,
        workspace: &str,
        _caller: &str,
        id: &TerminalId,
    ) -> Result<(), TerminalError> {
        let mut state = self.lock()?;
        Self::session(&mut state, workspace, id)?;
        self.close(&mut state, id.as_str())
    }

    /// 画面サイズの優先権を取得する。他の Client が持っていても奪う。
    pub fn claim(
        &self,
        workspace: &str,
        caller: &str,
        id: &TerminalId,
    ) -> Result<(), TerminalError> {
        let owner = {
            let mut state = self.lock()?;
            let session = Self::session(&mut state, workspace, id)?;
            session.owner = Some(caller.to_owned());
            session.owner.clone()
        };
        self.publish(workspace, id, TerminalEvent::Owner { owner });
        Ok(())
    }

    /// 画面サイズの優先権を手放す。他の Client が持っているなら拒否する。
    pub fn release(
        &self,
        workspace: &str,
        caller: &str,
        id: &TerminalId,
    ) -> Result<(), TerminalError> {
        let owner = {
            let mut state = self.lock()?;
            let session = Self::session(&mut state, workspace, id)?;
            if session
                .owner
                .as_deref()
                .is_some_and(|owner| owner != caller)
            {
                return Err(TerminalError::new(
                    "Terminal の画面サイズは他の Session が優先しています",
                ));
            }
            if session.owner.as_deref() == Some(caller) {
                session.owner = None;
            }
            session.owner.clone()
        };
        self.publish(workspace, id, TerminalEvent::Owner { owner });
        Ok(())
    }

    /// 切断した接続の優先権を解放する。PTY は残し、別の接続が再アタッチできる。
    pub fn release_session(&self, caller: &str) -> Result<(), TerminalError> {
        let mut released = Vec::new();
        {
            let mut state = self.lock()?;
            for session in state.sessions.values_mut() {
                if session.owner.as_deref() == Some(caller) {
                    session.owner = None;
                    released.push((session.workspace.clone(), session.id.clone()));
                }
            }
        }
        for (workspace, id) in released {
            self.publish(&workspace, &id, TerminalEvent::Owner { owner: None });
        }
        Ok(())
    }

    /// Workspace の Terminal を終了する。Workspace の破棄時に使う。
    pub fn close_workspace(&self, workspace: &str) -> Result<(), TerminalError> {
        let mut state = self.lock()?;
        let ids = state
            .sessions
            .iter()
            .filter(|(_, session)| session.workspace == workspace)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for id in ids {
            self.close(&mut state, &id)?;
        }
        Ok(())
    }
}
