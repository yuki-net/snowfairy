use crate::view::main::*;

impl Shell {
    pub fn tool_picker_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shell.tool_picker.is_none() {
            return;
        }

        let key = event.keystroke.key.as_str();
        if key == "escape" {
            self.close_tool_picker(window, cx);
            return;
        }
        if key == "backspace" {
            let mut query = self.shell.tool_picker_query.clone();
            query.pop();
            self.shell.set_tool_picker_query(query);
            cx.notify();
            return;
        }
        if key == "enter" {
            if let Some(panel_id) = self.shell.tool_picker.clone() {
                let views = self.picker_views(&panel_id);
                let index = if self.shell.tool_picker_selected < 0 {
                    0
                } else {
                    self.shell.tool_picker_selected as usize
                };
                if let Some((view, _)) = views.get(index) {
                    self.select_tool_from_picker(panel_id, view.clone(), window, cx);
                }
            }
            return;
        }
        if matches!(key, "down" | "arrowdown" | "up" | "arrowup") {
            let count = self
                .picker_views(self.shell.tool_picker.as_ref().unwrap())
                .len() as i32;
            if count > 0 {
                self.shell.tool_picker_selected = if matches!(key, "down" | "arrowdown") {
                    if self.shell.tool_picker_selected < 0 {
                        0
                    } else {
                        (self.shell.tool_picker_selected + 1) % count
                    }
                } else if self.shell.tool_picker_selected < 0 {
                    count - 1
                } else {
                    (self.shell.tool_picker_selected - 1 + count) % count
                };
                window.prevent_default();
                cx.notify();
            }
            return;
        }
        if event.keystroke.modifiers.control
            || event.keystroke.modifiers.alt
            || event.keystroke.modifiers.platform
        {
            return;
        }
        if let Some(character) = event
            .keystroke
            .key
            .chars()
            .next()
            .filter(|_| key.len() == 1)
        {
            let mut query = self.shell.tool_picker_query.clone();
            query.push(character);
            self.shell.set_tool_picker_query(query);
            window.prevent_default();
            cx.notify();
        }
    }

    pub(super) fn tool_matches(
        &self,
        contribution: &sf_protocol::extension_ui::UiContribution,
    ) -> bool {
        let query = self.shell.tool_picker_query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let title = self.contribution_title(contribution).to_lowercase();
        let view = contribution
            .view
            .as_ref()
            .map(|view| view.as_str())
            .unwrap_or_default()
            .to_lowercase();
        let suffix = view.rsplit('.').next().unwrap_or(view.as_str());
        title.contains(&query) || suffix.contains(&query)
    }

    pub(super) fn picker_views(
        &self,
        target: &PickerTarget,
    ) -> Vec<(ViewId, sf_protocol::extension_ui::ToolInstancePolicy)> {
        self.picker_contributions(target)
            .into_iter()
            .filter_map(|contribution| {
                Some((contribution.view.clone()?, contribution.instance_policy))
            })
            .collect()
    }

    pub(in crate::view::main) fn picker_contributions(
        &self,
        target: &PickerTarget,
    ) -> Vec<&sf_protocol::extension_ui::UiContribution> {
        let Some(position) = self.picker_position(target) else {
            return Vec::new();
        };
        self.feature_registry
            .tool_contributions(position)
            .into_iter()
            .filter(|contribution| self.tool_matches(contribution))
            .filter(|contribution| {
                contribution.view.as_ref().is_some_and(|view| {
                    self.feature_registry
                        .can_create_view(view, contribution.instance_policy)
                })
            })
            .collect()
    }

    pub(super) fn picker_position(&self, target: &PickerTarget) -> Option<ZonePosition> {
        match target {
            PickerTarget::Panel(panel_id) => self.shell.layout.zone_for_panel(panel_id),
            PickerTarget::Zone(position) => Some(*position),
        }
    }
}
