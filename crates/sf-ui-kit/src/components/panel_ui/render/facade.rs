use super::*;

pub(super) type Handler = Rc<dyn Fn(UiActionEvent, &mut Window, &mut App)>;
/// 宣言ツリーの入力ノードを実際に編集する Entity。
pub type PanelUiInputs = BTreeMap<UiNodeId, Entity<SearchInput>>;

/// 宣言ツリーを描画する。`on_action` はクリック・入力などの操作を受ける。
pub fn panel_ui(
    ui: &PanelUi,
    state: &UiState,
    on_action: impl Fn(UiActionEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    panel_ui_with_inputs(ui, state, &PanelUiInputs::new(), on_action, cx)
}

/// 入力ノードだけを `SearchInput` の Entity で描画する。ダイアログのように
/// 入力値の所有者が機能側にある画面で使う。
pub fn panel_ui_with_inputs(
    ui: &PanelUi,
    state: &UiState,
    inputs: &PanelUiInputs,
    on_action: impl Fn(UiActionEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let renderer = Renderer {
        state,
        inputs,
        handler: Rc::new(on_action),
        cx,
        rendered: Cell::new(0),
    };
    renderer
        .node(&ui.root, None)
        .unwrap_or_else(|| div().into_any_element())
}
