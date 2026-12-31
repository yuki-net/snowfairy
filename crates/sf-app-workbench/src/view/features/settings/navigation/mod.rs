use super::*;
use crate::view::components::{Icon, IconName, ListRowSize, list_row};
use gpui::{Animation, AnimationExt, AnyElement, Context, div, px};
use sf_protocol::settings::{SettingNode, SettingNodeKind, SettingPage};
use sf_ui_kit::{theme, tokens};

/// 行の下にある、最初に表示できる葉。無ければ行ごと描かない。
fn first_visible_page(node: &SettingNode, visible: &[&'static str]) -> Option<&'static str> {
    match node.kind {
        SettingNodeKind::Branch { children, .. } => children
            .iter()
            .find_map(|child| first_visible_page(child, visible)),
        SettingNodeKind::Page { page } => visible.contains(&page).then_some(page),
    }
}

mod navigation_branch;
mod navigation_leaf;
mod navigation_tree;
