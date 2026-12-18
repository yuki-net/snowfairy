use super::*;

pub(super) fn child_item() -> UiNode {
    row(
        "root-child",
        12.0,
        vec![
            text(
                "child-text",
                UiBinding::item("text"),
                UiTone::Secondary,
                UiWeight::Normal,
                11.0,
                0.0,
            ),
            text(
                "child-cpu",
                UiBinding::item("cpu"),
                UiTone::Secondary,
                UiWeight::Normal,
                11.0,
                0.0,
            ),
            text(
                "child-memory",
                UiBinding::item("memory"),
                UiTone::Secondary,
                UiWeight::Normal,
                11.0,
                0.0,
            ),
            text(
                "child-exited",
                UiBinding::text("exited"),
                UiTone::Secondary,
                UiWeight::Normal,
                11.0,
                0.0,
            )
            .visible(UiBinding::item("exited")),
        ],
    )
}

pub(in crate::view::features::resource_manager) fn panel_tree() -> &'static PanelUi {
    static TREE: OnceLock<PanelUi> = OnceLock::new();
    TREE.get_or_init(|| {
        let tree = panel_tree_inner();
        tree.validate(CORE_OWNER)
            .expect("Resource Manager の宣言ツリーは起動時に検証済みである必要がある");
        tree
    })
}

pub(in crate::view::features::resource_manager) use state::panel_state;
