use super::*;

impl FeatureRegistry {
    /// コンテンツ種別に対応する描画器を、宣言済みの全 View へ配線する。
    pub fn connect_renderer(
        &mut self,
        content_type: &str,
        renderer: SharedLifecycle,
    ) -> Vec<ViewId> {
        let views = self
            .provider_views
            .values()
            .flatten()
            .filter(|view| {
                self.declaration(view)
                    .is_some_and(|_| self.content_type(view) == Some(content_type))
            })
            .cloned()
            .collect::<Vec<_>>();
        for view in &views {
            self.lifecycles.insert(view.clone(), renderer.clone());
        }
        views
    }

    pub fn register_content_renderer(
        &mut self,
        content_type: impl Into<String>,
        renderer: SharedLifecycle,
    ) {
        self.content_renderers.insert(content_type.into(), renderer);
    }

    /// 追加された提供元の View へ、既に登録済みの描画器を接続する。
    pub fn reconnect_registered_renderers(&mut self) {
        let renderers = self
            .content_renderers
            .iter()
            .map(|(kind, renderer)| (kind.clone(), renderer.clone()))
            .collect::<Vec<_>>();
        for (kind, renderer) in renderers {
            self.connect_renderer(&kind, renderer);
        }
    }

    pub fn content_type(&self, view: &ViewId) -> Option<&str> {
        self.content_types.get(view).map(String::as_str)
    }

    /// 署名済み宣言から `UiContribution` の公開属性を更新する。
    pub fn set_view_presentation(
        &mut self,
        view: &ViewId,
        default_zone: ZonePosition,
        multiple_instances: bool,
        open_command: Option<CommandId>,
    ) {
        self.set_view_default_zone(view, default_zone);
        self.set_view_instance_policy(
            view,
            if multiple_instances {
                ToolInstancePolicy::Multiple
            } else {
                ToolInstancePolicy::Shared
            },
        );
        let _ = self.set_view_open_command(view.clone(), open_command);
    }

    pub fn provider_view_ids(&self) -> impl Iterator<Item = &ViewId> {
        self.provider_views.values().flatten()
    }

    pub fn can_create_view(&self, view: &ViewId, policy: ToolInstancePolicy) -> bool {
        if self.unavailable_views.contains(view)
            || self
                .content_types
                .get(view)
                .is_some_and(|content_type| !self.content_renderers.contains_key(content_type))
        {
            return false;
        }
        match policy {
            ToolInstancePolicy::Shared => {
                self.shared_views.contains_key(view) || self.lifecycles.contains_key(view)
            }
            ToolInstancePolicy::Multiple => self.lifecycles.contains_key(view),
        }
    }

    /// 提供元の現在の稼働状態を反映する。既存の個体は切断時に終了しない。
    pub fn set_view_available(&mut self, view: ViewId, available: bool) {
        if available {
            self.unavailable_views.remove(&view);
        } else {
            self.unavailable_views.insert(view);
        }
    }

    /// View の宣言。タブの追加方針や Resource 参照の宣言を Shell が読む。
    pub fn declaration(&self, view: &ViewId) -> Option<&UiContribution> {
        self.descriptors
            .values()
            .flat_map(|feature| &feature.contributions)
            .find(|contribution| contribution.view.as_ref() == Some(view))
    }

    pub fn lifecycle_views(&self) -> Vec<ViewId> {
        self.lifecycles.keys().cloned().collect()
    }

    pub fn lifecycle(&self, view: &ViewId) -> Option<&SharedLifecycle> {
        self.lifecycles.get(view)
    }

    /// 機能が現在持っている個体。Layout から消えた個体の解放に使う。
    pub fn view_instances(&self, view: &ViewId) -> Vec<ViewInstanceId> {
        self.instances
            .iter()
            .filter(|(_, (owner, _))| owner == view)
            .map(|(instance, _)| instance.clone())
            .collect()
    }

    /// 機能の購読を1回だけ始める。backend の通知は receiver を1度しか返さない。
    pub fn ensure_started(&mut self, view: &ViewId, notify: ViewNotifier, cx: &mut App) {
        if !self.started.insert(view.clone()) {
            return;
        }
        if let Some(lifecycle) = self.lifecycles.get_mut(view) {
            lifecycle.borrow_mut().start(notify, cx);
        }
    }

    pub fn ensure_view_instance(
        &mut self,
        view: &ViewId,
        instance: &ViewInstanceId,
        cx: &mut App,
    ) -> bool {
        if let Some((definition, _)) = self.instances.get(instance) {
            return definition == view;
        }
        if self.unavailable_views.contains(view)
            || self
                .content_types
                .get(view)
                .is_some_and(|content_type| !self.content_renderers.contains_key(content_type))
        {
            return false;
        }
        let policy = self
            .descriptors
            .values()
            .flat_map(|feature| &feature.contributions)
            .find(|contribution| contribution.view.as_ref() == Some(view))
            .map(|contribution| contribution.instance_policy);
        let entity = match policy {
            Some(ToolInstancePolicy::Multiple) => self
                .lifecycles
                .get(view)
                .and_then(|lifecycle| lifecycle.borrow_mut().create(instance, cx)),
            Some(ToolInstancePolicy::Shared) => {
                self.shared_views.get(view).cloned().or_else(|| {
                    self.lifecycles
                        .get(view)
                        .and_then(|lifecycle| lifecycle.borrow_mut().create(instance, cx))
                })
            }
            None => None,
        };
        let Some(entity) = entity else {
            return false;
        };
        self.instances
            .insert(instance.clone(), (view.clone(), entity));
        true
    }

    /// タブの表示状態と参照先 Resource を個体へ伝える。
    pub fn activate_instance(
        &mut self,
        view: &ViewId,
        instance: &ViewInstanceId,
        resource: Option<&str>,
        visible: bool,
        cx: &mut App,
    ) {
        if let Some(lifecycle) = self.lifecycles.get_mut(view) {
            lifecycle
                .borrow_mut()
                .activate(instance, resource, visible, cx);
        }
    }

    /// タブが Layout から消えた。個体を所有する機能から配線を外す。
    ///
    /// Resource の終了は行わない。Task 切替や Layout の置き換えでタブが消えただけの
    /// 場合に Session を止めないため、終了は明示的な close 経路だけが行う。
    pub fn release_instance(&mut self, view: &ViewId, instance: &ViewInstanceId, cx: &mut App) {
        if let Some(lifecycle) = self.lifecycles.get_mut(view) {
            lifecycle.borrow_mut().release(instance);
        }
        self.instances.remove(instance);
        let _ = cx;
    }

    pub fn deactivate_instance(&mut self, view: &ViewId, instance: &ViewInstanceId, cx: &mut App) {
        if let Some(lifecycle) = self.lifecycles.get_mut(view) {
            lifecycle.borrow_mut().deactivate(instance, cx);
        }
        self.instances.remove(instance);
    }

    /// 個体を所有する機能から Layout への要求を取り出す。
    pub fn take_view_requests(&mut self) -> Vec<(ViewId, ViewRequest)> {
        let mut requests = Vec::new();
        for (view, lifecycle) in &self.lifecycles {
            for request in lifecycle.borrow_mut().take_requests() {
                requests.push((view.clone(), request));
            }
        }
        requests
    }
}

mod changed;
