use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChromeSlot {
    pub id: String,
    pub source: ChromeSlotSource,
    pub surface: ChromeSurface,
    pub region: ChromeRegion,
    pub order: i32,
    pub hidden: bool,
    pub visibility: ChromeItemVisibility,
}

impl ChromeSlot {
    pub(super) fn placement(&self) -> ChromeSlotPlacement {
        ChromeSlotPlacement {
            id: self.id.clone(),
            surface: self.surface,
            region: self.region,
            order: self.order,
            hidden: self.hidden,
        }
    }
}

impl ChromeState {
    pub fn tab_display(&self) -> TabDisplay {
        self.layout.tab_display
    }
}

/// 並び順の間隔。ドロップ位置の前後へ挿入する余白として使う。
/// 並び順の間隔。ドロップ位置の前後へ挿入する余白として使う。
pub(super) const SLOT_ORDER_STEP: i32 = 10;
