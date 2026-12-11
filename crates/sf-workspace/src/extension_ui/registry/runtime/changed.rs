use super::*;

impl FeatureRegistry {
    /// 外部の変更通知を受けた。個体を所有する機能へ再取得を促す。
    pub fn changed(&mut self, cx: &mut App) {
        for lifecycle in self.lifecycles.values() {
            lifecycle.borrow_mut().changed(cx);
        }
    }

    pub fn instance_view(&self, instance: &ViewInstanceId) -> Option<&AnyView> {
        self.instances.get(instance).map(|(_, entity)| entity)
    }

    pub fn close_view_instance(&mut self, instance: &ViewInstanceId) {
        // 表示Entityへの参照だけを解放する。Resourceの終了APIは呼ばない。
        self.instances.remove(instance);
    }

    pub fn set_visible_views(&mut self, views: impl IntoIterator<Item = ViewId>) {
        self.visible_views = views.into_iter().collect();
        self.recompute();
    }

    pub fn register(
        &mut self,
        descriptor: FeatureDescriptor,
    ) -> Result<(), FeatureRegistrationError> {
        if self.descriptors.contains_key(&descriptor.id) {
            return Err(FeatureRegistrationError::Duplicate(descriptor.id));
        }
        // 表示形式（テキスト / アイコン / 両方）を全機能で切り替えるため、
        // 登録時点でアイコン所持を必須にする。
        if descriptor
            .contributions
            .iter()
            .any(|contribution| contribution.icon.as_str().is_empty())
        {
            return Err(FeatureRegistrationError::MissingIcon(descriptor.id));
        }
        let is_core = descriptor.kind == FeatureKind::Core;
        self.states.insert(
            descriptor.id.clone(),
            FeatureState {
                installed: true,
                loaded: is_core,
                running: is_core,
            },
        );
        self.descriptors.insert(descriptor.id.clone(), descriptor);
        Ok(())
    }

    pub fn state(&self, id: &str) -> FeatureState {
        self.states
            .iter()
            .find_map(|(feature_id, state)| (feature_id.as_str() == id).then_some(*state))
            .unwrap_or_default()
    }

    pub fn descriptor(&self, id: &str) -> Option<&FeatureDescriptor> {
        self.descriptors
            .iter()
            .find_map(|(feature_id, descriptor)| (feature_id.as_str() == id).then_some(descriptor))
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.state(id).running
    }

    pub fn contributions(&self, slot: UiSlot) -> Vec<&UiContribution> {
        let mut contributions = self
            .descriptors
            .values()
            .flat_map(|descriptor| descriptor.contributions.iter())
            .filter(|contribution| {
                contribution.slot == slot
                    && contribution
                        .view
                        .as_ref()
                        .is_none_or(|view| !self.unavailable_views.contains(view))
            })
            .collect::<Vec<_>>();
        contributions.sort_by_key(|contribution| contribution.order);
        contributions
    }

    pub fn zone_contributions(&self, position: ZonePosition) -> Vec<&UiContribution> {
        let workspace_open = self.workspace_open;
        let capabilities = &self.capabilities;
        let mut contributions = self
            .descriptors
            .values()
            .flat_map(|descriptor| descriptor.contributions.iter())
            .filter(|contribution| {
                contribution.view.is_some()
                    && contribution.allowed_zones.contains(&position)
                    && is_visible(&contribution.visibility, workspace_open, capabilities)
            })
            .collect::<Vec<_>>();
        contributions.sort_by_key(|contribution| contribution.order);
        contributions
    }

    pub fn tool_contributions(&self, position: ZonePosition) -> Vec<&UiContribution> {
        self.zone_contributions(position)
            .into_iter()
            .filter(|contribution| {
                contribution.slot != UiSlot::SettingsPage && contribution.show_in_picker
            })
            .collect()
    }

    pub fn set_active_view(&mut self, slot: UiSlot, view: Option<ViewId>) {
        match view {
            Some(view) => {
                self.active_views.insert(slot, view);
            }
            None => {
                self.active_views.remove(&slot);
            }
        }
        self.recompute();
    }

    pub fn set_zone_active_view(&mut self, zone: ZonePosition, view: Option<ViewId>) {
        let slot = match zone {
            ZonePosition::Left => UiSlot::ToolDock,
            ZonePosition::Main => UiSlot::EditorDecoration,
            ZonePosition::Bottom => UiSlot::BottomDock,
            ZonePosition::Right => UiSlot::SideDock,
        };
        self.set_active_view(slot, view);
    }

    pub fn activate(&mut self, event: ActivationEvent) {
        match event {
            ActivationEvent::WorkspaceOpened => self.workspace_open = true,
            ActivationEvent::LanguageChanged(language) => self.active_language = language,
            ActivationEvent::WorkspaceCapabilityChanged(capability, enabled) => {
                if enabled {
                    self.capabilities.insert(capability);
                } else {
                    self.capabilities.remove(&capability);
                }
            }
            ActivationEvent::CommandInvoked(command) => {
                self.active_commands.insert(command);
            }
        }
        self.recompute();
    }

    pub fn deactivate_command(&mut self, command: &CommandId) {
        self.active_commands.remove(command);
        self.recompute();
    }

    pub fn set_command_active(&mut self, command: CommandId, active: bool) {
        if active {
            self.active_commands.insert(command);
        } else {
            self.active_commands.remove(&command);
        }
        self.recompute();
    }

    pub(crate) fn recompute(&mut self) {
        for descriptor in self.descriptors.values() {
            let Some(state) = self.states.get_mut(&descriptor.id) else {
                continue;
            };
            if descriptor.kind == FeatureKind::Core {
                state.loaded = true;
                state.running = true;
                continue;
            }
            let should_run = descriptor
                .activation
                .iter()
                .any(|condition| match condition {
                    ActivationCondition::OnWorkspaceOpen => self.workspace_open,
                    ActivationCondition::OnLanguage(language) => {
                        self.active_language.as_ref() == Some(language)
                    }
                    ActivationCondition::OnCommand(command) => {
                        self.active_commands.contains(command)
                    }
                    ActivationCondition::OnView(view) => {
                        self.visible_views.contains(view)
                            || self.active_views.values().any(|active| active == view)
                    }
                    ActivationCondition::OnWorkspaceCapability(capability) => {
                        self.capabilities.contains(capability)
                    }
                });
            state.loaded |= should_run;
            state.running = should_run;
        }
    }
}
