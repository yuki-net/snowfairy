mod animated;
mod assets;
mod catalog;
mod element;
mod file_catalog;
mod file_element;
mod motion;

pub use animated::AnimatedIcon;
pub use assets::IconAssets;
pub use catalog::IconName;
#[allow(unused_imports)] // 既存画面の置換を行わず、段階的に利用する。
pub use element::Icon;
pub use file_catalog::FileIconId;
pub use file_element::FileIcon;
pub use motion::{
    ANIMATED_ICONS, AnimatedIconPart, IconMotion, IconState, RectPartMotion, animated_parts,
};
