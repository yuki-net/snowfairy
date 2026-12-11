use super::*;

impl Shell {
    pub(super) fn tab_states(&self) -> Vec<TabState> {
        self.shell
            .layout
            .placements()
            .into_iter()
            .filter_map(|(tab, _)| {
                let view = tab.view_id()?.clone();
                Some(TabState {
                    resource: tab.resource().map(ToOwned::to_owned),
                    visible: self.tab_visible(&tab),
                    instance: tab.instance_id(),
                    view,
                })
            })
            .collect()
    }
}
