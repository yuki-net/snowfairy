use super::*;

impl ShellState {
    pub fn bottom_spans_left_layout(&self, now: Instant) -> bool {
        self.bottom_span_left_transition
            .as_ref()
            .map(|transition| transition.spans_layout(now))
            .unwrap_or(self.layout.bottom_span_left)
    }

    pub fn bottom_spans_right_layout(&self, now: Instant) -> bool {
        self.bottom_span_right_transition
            .as_ref()
            .map(|transition| transition.spans_layout(now))
            .unwrap_or(self.layout.bottom_span_right)
    }

    pub fn bottom_left_extent(&self, now: Instant) -> f32 {
        self.bottom_span_left_transition
            .as_ref()
            .map(|transition| transition.bottom_extent(now))
            .unwrap_or(if self.layout.bottom_span_left {
                1.0
            } else {
                0.0
            })
    }

    pub fn bottom_right_extent(&self, now: Instant) -> f32 {
        self.bottom_span_right_transition
            .as_ref()
            .map(|transition| transition.bottom_extent(now))
            .unwrap_or(if self.layout.bottom_span_right {
                1.0
            } else {
                0.0
            })
    }

    pub fn left_side_shortening(&self, now: Instant) -> f32 {
        self.bottom_span_left_transition
            .as_ref()
            .map(|transition| transition.side_shortening(now))
            .unwrap_or(if self.layout.bottom_span_left {
                1.0
            } else {
                0.0
            })
    }

    pub fn right_side_shortening(&self, now: Instant) -> f32 {
        self.bottom_span_right_transition
            .as_ref()
            .map(|transition| transition.side_shortening(now))
            .unwrap_or(if self.layout.bottom_span_right {
                1.0
            } else {
                0.0
            })
    }

    pub fn bottom_span_is_animating(&self, now: Instant) -> bool {
        self.bottom_span_left_transition
            .as_ref()
            .is_some_and(|transition| transition.is_active(now))
            || self
                .bottom_span_right_transition
                .as_ref()
                .is_some_and(|transition| transition.is_active(now))
    }
    pub fn panels(&self) -> Vec<&PanelHost> {
        self.layout.panels()
    }

    pub fn set_tool_picker_query(&mut self, query: impl Into<String>) {
        self.tool_picker_query = query.into();
        self.tool_picker_selected = -1;
    }

    pub fn next_tool_instance(
        &mut self,
        view: &sf_protocol::extension_ui::ViewId,
    ) -> Result<ViewInstanceId, getrandom::Error> {
        // 復元・移動・非表示の経路に依存せず、Layout全体の個体IDと照合する。
        loop {
            // Window・非表示Task・再起動をまたぐため、Layout内の連番に依存しない。
            let mut bytes = [0u8; 16];
            getrandom::fill(&mut bytes)?;
            let token = bytes
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            let instance = ViewInstanceId::new(format!("{}:{token}", view.as_str()));
            if !self
                .panels()
                .iter()
                .any(|panel| panel.tabs.iter().any(|tab| tab.instance_id() == instance))
            {
                return Ok(instance);
            }
        }
    }

    pub fn synchronize_documents(&mut self, documents: &[DocumentTab]) {
        let valid = documents
            .iter()
            .map(|document| &document.id)
            .collect::<Vec<_>>();
        let stale = self
            .layout
            .placements()
            .into_iter()
            .filter(|(tab, _)| matches!(tab, PanelTab::Document(id) if !valid.contains(&id)))
            .collect::<Vec<_>>();
        for (tab, panel_id) in stale {
            self.layout.remove_tab(&panel_id, &tab, Instant::now());
        }
        let next_active = documents
            .iter()
            .find(|document| document.active)
            .map(|document| document.id.clone());
        let active_changed = next_active != self.active_document;
        for document in documents {
            let tab = PanelTab::Document(document.id.clone());
            if !self.panels().iter().any(|panel| panel.contains(&tab)) {
                let _ = self.layout.open_tab(ZonePosition::Main, tab.clone());
            }
            if document.active {
                // 同じactive documentのままsnapshotが更新されても、
                // 利用者が選んだToolタブをDocumentタブへ戻さない。
                let tool_active = self
                    .layout
                    .panel_for_tab(&tab)
                    .and_then(|panel_id| self.layout.panel(&panel_id))
                    .is_some_and(|panel| matches!(panel.active, Some(PanelTab::Tool { .. })));
                if active_changed || !tool_active {
                    self.layout.activate_existing_tab(&tab);
                    if active_changed {
                        self.focused_panel = self.layout.panel_for_tab(&tab);
                    }
                }
            }
        }
        self.active_document = next_active;
    }

    /// 表示中のパネルで前面にある View。機能の有効化の判定に使う。
    pub fn visible_views(&self) -> Vec<sf_protocol::extension_ui::ViewId> {
        self.layout
            .visible_panels()
            .filter_map(|panel| {
                self.visible_active(panel)
                    .and_then(PanelTab::view_id)
                    .cloned()
            })
            .collect()
    }
}
