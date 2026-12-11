use super::*;

/// タブの表示状態を1つの View について解決した結果。
pub(crate) struct TabState {
    pub(crate) view: ViewId,
    pub(crate) instance: ViewInstanceId,
    pub(crate) resource: Option<String>,
    pub(crate) visible: bool,
}
