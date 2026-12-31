use gpui::{App, Global};
use sf_protocol::extension_ui::ViewId;

/// 現在フォーカス中のパネルが表示している View。
#[derive(Default)]
pub struct FocusScope {
    focused_view: Option<ViewId>,
}

impl Global for FocusScope {}

pub fn set_focused_view(cx: &mut App, focused_view: Option<ViewId>) {
    if cx
        .try_global::<FocusScope>()
        .is_some_and(|scope| scope.focused_view == focused_view)
    {
        return;
    }
    cx.default_global::<FocusScope>().focused_view = focused_view;
}

pub fn is_view_focused(view: &str, cx: &App) -> bool {
    cx.try_global::<FocusScope>()
        .and_then(|scope| scope.focused_view.as_ref())
        .is_some_and(|focused| focused.as_str() == view)
}
