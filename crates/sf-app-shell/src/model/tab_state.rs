use sf_protocol::extension_ui::ViewId;
use sf_protocol::ids::DocumentId;

pub use sf_protocol::extension_ui::ViewInstanceId;

/// Panel内のTabの所属を識別する。ZoneやResourceの識別子とは独立する。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PanelId(pub(crate) u64);

impl PanelId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn as_str(&self) -> String {
        format!("panel-{}", self.0)
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        value.strip_prefix("panel-")?.parse().ok().map(Self)
    }
}

/// 単一実体を共有する View の個体 ID。個体の命名は Client 側の配置規則とする。
pub fn shared_tool_instance(view: &ViewId) -> ViewInstanceId {
    ViewInstanceId::new(format!("shared:{}", view.as_str()))
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum PanelTab {
    Document(DocumentId),
    Tool {
        view: ViewId,
        /// タブの個体。Resource ID とは独立し、同じ種類のタブを複数持てる。
        instance: ViewInstanceId,
        /// 機能が所有する外部 Resource を参照するタブの Resource ID。
        ///
        /// `UiContribution::references_external_resource` を宣言した View だけが持つ。
        /// Resource の生成・解決・終了は宣言した機能が行い、Layout は ID を保持するだけ。
        resource: Option<String>,
    },
}

impl PanelTab {
    pub fn with_view(&self, new_view: ViewId) -> Self {
        match self {
            Self::Tool {
                instance, resource, ..
            } => Self::Tool {
                view: new_view,
                instance: instance.clone(),
                resource: resource.clone(),
            },
            Self::Document(_) => self.clone(),
        }
    }
    pub fn tool(view: impl Into<ViewId>) -> Self {
        let view = view.into();
        Self::Tool {
            instance: shared_tool_instance(&view),
            view,
            resource: None,
        }
    }

    pub fn tool_instance(view: impl Into<ViewId>, instance: impl Into<ViewInstanceId>) -> Self {
        Self::Tool {
            view: view.into(),
            instance: instance.into(),
            resource: None,
        }
    }

    /// 機能が所有する外部 Resource を参照するタブ。
    ///
    /// 個体はタブごとに独立し、同じ Resource へは `resource` で戻す。
    /// Resource ID の意味は宣言した機能が決める。
    pub fn external(
        view: impl Into<ViewId>,
        instance: impl Into<ViewInstanceId>,
        resource: Option<String>,
    ) -> Self {
        Self::Tool {
            view: view.into(),
            instance: instance.into(),
            resource,
        }
    }

    /// タブの参照先 Resource を差し替える。個体 ID は変えない。
    pub fn with_resource(&self, resource: Option<String>) -> Self {
        match self {
            Self::Tool { view, instance, .. } => Self::Tool {
                view: view.clone(),
                instance: instance.clone(),
                resource,
            },
            Self::Document(_) => self.clone(),
        }
    }

    /// 外部 Resource を参照するタブの Resource ID。未確定なら `None`。
    pub fn resource(&self) -> Option<&str> {
        match self {
            Self::Tool { resource, .. } => resource.as_deref(),
            Self::Document(_) => None,
        }
    }

    pub fn view_id(&self) -> Option<&ViewId> {
        match self {
            Self::Tool { view, .. } => Some(view),
            Self::Document(_) => None,
        }
    }

    pub fn instance_id(&self) -> ViewInstanceId {
        match self {
            Self::Tool { instance, .. } => instance.clone(),
            Self::Document(id) => ViewInstanceId::new(format!("document:{}", id.as_str())),
        }
    }

    pub fn stable_view_key(&self) -> String {
        self.instance_id().as_str().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_tabs_rebind_their_resource_without_changing_the_instance() {
        let tab = PanelTab::external("snowfairy.view.terminal", "terminal:one", None);
        let bound = tab.with_resource(Some("terminal-a".into()));
        assert_eq!(tab.resource(), None);
        assert_eq!(bound.resource(), Some("terminal-a"));
        assert_eq!(tab.instance_id(), bound.instance_id());
        assert_eq!(
            bound.view_id().map(ViewId::as_str),
            Some("snowfairy.view.terminal")
        );
    }
}
