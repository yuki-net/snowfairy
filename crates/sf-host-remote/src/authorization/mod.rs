use std::{error::Error, fmt};

use sf_protocol::wire::{CapabilityId, CapabilitySet, RequestBody, SessionId, WorkspaceId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionGrant {
    session_id: SessionId,
    workspace_id: WorkspaceId,
    capabilities: CapabilitySet,
}

impl SessionGrant {
    pub(crate) fn from_authenticated(
        session_id: SessionId,
        workspace_id: WorkspaceId,
        capabilities: CapabilitySet,
    ) -> Self {
        Self {
            session_id,
            workspace_id,
            capabilities,
        }
    }

    pub fn session_id(&self) -> &SessionId {
        &self.session_id
    }

    pub fn workspace_id(&self) -> &WorkspaceId {
        &self.workspace_id
    }

    pub fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }

    pub fn require_workspace(&self, workspace_id: &WorkspaceId) -> Result<(), AuthorizationError> {
        if &self.workspace_id == workspace_id {
            Ok(())
        } else {
            Err(AuthorizationError::WorkspaceDenied)
        }
    }

    /// Workspace 切替の許可。`workspace.switch` を持つ Session だけが、
    /// 接続中の Workspace を離れて別の Workspace へ付け替えられる。
    pub fn require_workspace_switch(&self) -> Result<(), AuthorizationError> {
        self.require_capability(
            &CapabilityId::try_new(sf_protocol::wire::capability::WORKSPACES_SWITCH)
                .expect("built-in capability must be valid"),
        )
    }

    /// 同じ Session のまま接続先 Workspace を差し替えた grant を返す。
    pub fn with_workspace(&self, workspace_id: WorkspaceId) -> Self {
        Self {
            session_id: self.session_id.clone(),
            workspace_id,
            capabilities: self.capabilities.clone(),
        }
    }

    pub fn require_capability(&self, capability: &CapabilityId) -> Result<(), AuthorizationError> {
        if self.capabilities.contains(capability) {
            Ok(())
        } else {
            Err(AuthorizationError::CapabilityDenied(
                capability.as_str().to_owned(),
            ))
        }
    }

    pub(crate) fn require_request(&self, request: &RequestBody) -> Result<(), AuthorizationError> {
        // 拡張イベントの発行は extension_id を呼び出し元が自由に選べるため、
        // extensions.execute だけでは他の拡張の名前を借りられてしまう。wire からの
        // 発行は Host の管理権限を持つ Session に限る。拡張自身は broker 経由で
        // 発行するので、拡張機能は影響を受けない (#491)。
        if matches!(request, RequestBody::HostExtensionEvent(_)) {
            let manage = CapabilityId::try_new(sf_protocol::wire::capability::HOST_MANAGE)
                .expect("built-in capability must be valid");
            return self.require_capability(&manage);
        }
        let owner_override = matches!(
            request,
            RequestBody::HostRegister(_)
                | RequestBody::HostExtensionSetEnabled(_)
                | RequestBody::HostExtensionSetCapability(_)
                | RequestBody::HostExtensionDispatch(_)
        ) && self
            .capabilities
            .iter()
            .any(|value| value.as_str() == sf_protocol::wire::capability::HOST_MANAGE);
        // capability を要求しない要求は、接続済みの Session なら誰でも使える。
        if let Some(capability) = request.required_capability()
            && !owner_override
        {
            self.require_capability(
                &CapabilityId::try_new(capability)
                    .expect("built-in request capability must be valid"),
            )?;
        }
        if matches!(request, RequestBody::WorkbenchPut(_)) {
            let read = CapabilityId::try_new(sf_protocol::wire::capability::WORKSPACE_SYNC)
                .expect("built-in capability must be valid");
            self.require_capability(&read)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthorizationError {
    WorkspaceDenied,
    CapabilityDenied(String),
}

impl fmt::Display for AuthorizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorkspaceDenied => {
                formatter.write_str("workspace is not granted to this session")
            }
            Self::CapabilityDenied(capability) => {
                write!(formatter, "capability is not granted: {capability}")
            }
        }
    }
}

impl Error for AuthorizationError {}

#[cfg(test)]
mod tests;
