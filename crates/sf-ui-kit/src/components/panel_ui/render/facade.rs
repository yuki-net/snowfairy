use super::*;

pub(super) type Handler = Rc<dyn Fn(UiActionEvent, &mut Window, &mut App)>;

/// 入力欄 Entity の参照キー。
///
/// 繰返し項目の中では同じ宣言でも行ごとに別の入力欄になる。行のキーを含めないと、
/// 2 行の入力が同じ本文を共有してしまう。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PanelInputKey(SharedString);

impl PanelInputKey {
    /// 繰返しの外にある入力欄。
    pub fn node(id: &UiNodeId) -> Self {
        Self(SharedString::new(id.as_str()))
    }

    /// 繰返し項目の中にある入力欄。
    pub fn row(item: &UiItem, id: &UiNodeId) -> Self {
        Self(SharedString::new(format!(
            "{}/{}",
            item.key.as_str(),
            id.as_str()
        )))
    }

    /// 行の中かどうかでキーを選ぶ。
    pub fn of(node: &UiNodeId, item: Option<&UiItem>) -> Self {
        match item {
            Some(item) => Self::row(item, node),
            None => Self::node(node),
        }
    }
}

/// 宣言ツリーの入力ノードを実際に編集する Entity。
pub type PanelUiInputs = BTreeMap<PanelInputKey, Entity<SearchInput>>;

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
