use super::*;

/// 宣言の binding を状態で解決する。`Err(())` はキー未解決。
///
/// 型の判定は呼び出し側に残す（テキストは空、真偽値は偽など、用途ごとに扱いが違う）。
fn resolve<'b>(
    state: &'b UiState,
    binding: &'b UiBinding,
    item: Option<&'b UiItem>,
) -> Result<&'b UiValue, ()> {
    match binding {
        UiBinding::Literal { value } => Ok(value),
        UiBinding::State { key } => state.get(key).ok_or(()),
        UiBinding::Item { key } => item.and_then(|entry| entry.get(key)).ok_or(()),
    }
}

/// 宣言の行リストバインディングを状態で解決した項目。未解決と型不一致は空。
///
/// 行ごとの入力欄のように、描画器の外で項目を要るときに使う。
pub fn panel_items<'b>(
    state: &'b UiState,
    binding: &'b UiBinding,
    item: Option<&'b UiItem>,
) -> &'b [UiItem] {
    match resolve(state, binding, item) {
        Ok(UiValue::Items(items)) => items,
        Ok(_) => {
            tracing::warn!("行リストバインディングの値が行リストではないため空にします");
            &[]
        }
        Err(()) => &[],
    }
}

/// 宣言の binding を状態で解決したテキスト。未解決と型不一致は空文字。
///
/// 入力欄の初期値と placeholder のように、描画器の外で値を要るときに使う。
pub fn panel_text_value(state: &UiState, binding: &UiBinding, item: Option<&UiItem>) -> String {
    match resolve(state, binding, item) {
        Ok(UiValue::Text(text)) => text.clone(),
        Ok(_) => {
            tracing::warn!("テキストバインディングの値が文字列ではないため空文字にします");
            String::new()
        }
        // 未解決キーは表示を空にする。可視バインディングは false で隠す。
        Err(()) => String::new(),
    }
}

impl Renderer<'_> {
    pub(super) fn event(
        &self,
        node: &UiNode,
        action: &UiAction,
        item: Option<&UiItem>,
        value: Option<String>,
    ) -> UiActionEvent {
        UiActionEvent {
            node: UiNodeId::new(node.id.as_str()),
            action: action.clone(),
            item: item.map(|entry| entry.key.clone()),
            value,
        }
    }

    /// `Err(())` はキー未解決。型不一致は `Ok` の値を見て呼び出し側が判定する。
    pub(super) fn resolve<'b>(
        &'b self,
        binding: &'b UiBinding,
        item: Option<&'b UiItem>,
    ) -> Result<&'b UiValue, ()> {
        resolve(self.state, binding, item)
    }

    pub(super) fn text_value(&self, binding: &UiBinding, item: Option<&UiItem>) -> String {
        panel_text_value(self.state, binding, item)
    }

    pub(super) fn boolean(&self, binding: &UiBinding, item: Option<&UiItem>) -> bool {
        match self.resolve(binding, item) {
            Ok(UiValue::Bool(value)) => *value,
            Ok(_) => {
                tracing::warn!("可視バインディングの値が真偽値ではないため非表示にします");
                false
            }
            Err(()) => false,
        }
    }

    pub(super) fn items<'b>(
        &'b self,
        binding: &'b UiBinding,
        item: Option<&'b UiItem>,
    ) -> &'b [UiItem] {
        panel_items(self.state, binding, item)
    }

    /// 1 回の描画で展開する行数を上限で切る。
    pub(super) fn rows<'b>(
        &'b self,
        binding: &'b UiBinding,
        item: Option<&'b UiItem>,
    ) -> &'b [UiItem] {
        let items = self.items(binding, item);
        if items.len() > MAX_PANEL_UI_ROWS {
            tracing::warn!(
                limit = MAX_PANEL_UI_ROWS,
                "パネル UI の行数が上限を超えたため切り捨てます"
            );
            &items[..MAX_PANEL_UI_ROWS]
        } else {
            items
        }
    }
}
