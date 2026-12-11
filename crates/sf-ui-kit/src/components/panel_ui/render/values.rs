use super::*;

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
        match binding {
            UiBinding::Literal { value } => Ok(value),
            UiBinding::State { key } => self.state.get(key).ok_or(()),
            UiBinding::Item { key } => item.and_then(|entry| entry.get(key)).ok_or(()),
        }
    }

    pub(super) fn text_value(&self, binding: &UiBinding, item: Option<&UiItem>) -> String {
        match self.resolve(binding, item) {
            Ok(UiValue::Text(text)) => text.clone(),
            Ok(_) => {
                tracing::warn!("テキストバインディングの値が文字列ではないため空文字にします");
                String::new()
            }
            // 未解決キーは表示を空にする。可視バインディングは false で隠す。
            Err(()) => String::new(),
        }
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
        match self.resolve(binding, item) {
            Ok(UiValue::Items(items)) => items,
            Ok(_) => {
                tracing::warn!("行リストバインディングの値が行リストではないため空にします");
                &[]
            }
            Err(()) => &[],
        }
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
