//! 開いている root window の一覧。ほかの root を型付きのまま辿るために持つ。

use gpui::{AnyWindowHandle, App, Entity, EntityId, Global, WeakEntity};

use super::DesktopRoot;

#[derive(Default)]
pub(crate) struct OpenRoots(Vec<(AnyWindowHandle, WeakEntity<DesktopRoot>)>);

impl Global for OpenRoots {}

impl OpenRoots {
    /// root を登録する。閉じた root と、同じ root の古い登録は外す。
    pub(crate) fn register(handle: AnyWindowHandle, root: WeakEntity<DesktopRoot>, cx: &mut App) {
        let roots = &mut cx.default_global::<Self>().0;
        roots.retain(|(_, known)| {
            known.upgrade().is_some() && known.entity_id() != root.entity_id()
        });
        roots.push((handle, root));
    }

    /// 開いている root のうち、`except` 以外。
    pub(crate) fn others(
        except: EntityId,
        cx: &App,
    ) -> Vec<(AnyWindowHandle, Entity<DesktopRoot>)> {
        cx.try_global::<Self>()
            .map(|roots| {
                roots
                    .0
                    .iter()
                    .filter_map(|(handle, root)| {
                        let root = root.upgrade()?;
                        (root.entity_id() != except).then_some((*handle, root))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}
