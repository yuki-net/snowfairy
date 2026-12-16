use crate::view::main::*;

impl Shell {
    pub fn schedule_empty_close(&mut self, panel_id: PanelId, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            Timer::after(crate::model::panel_transition::PANEL_ANIMATION_DURATION).await;
            let _ = this.update(cx, |shell, cx| {
                shell.shell.layout.finish_empty_close(&panel_id);
                shell.refresh_feature_activation(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// タブ右クリックの「分割」を、Zoneの成長端へTabを移す既存の配置操作へ接続する。
    /// 移動元にTabが残る場合だけ成立し、空Panelは作らない。
    pub(in crate::view::main) fn split_tab_in_panel(
        &mut self,
        panel: PanelId,
        tab: PanelTab,
        cx: &mut Context<Self>,
    ) {
        if !self.shell.layout.can_split_tab(&panel, &tab) {
            return;
        }
        let Some(position) = self.shell.layout.zone_for_panel(&panel) else {
            return;
        };
        let Some(target) = self.shell.layout.growth_panel(position) else {
            return;
        };
        let Some(edge) = self.shell.layout.split_edge(position) else {
            return;
        };
        self.drop_panel_tab(
            panel,
            tab,
            PanelDrop::Edge {
                panel: target,
                edge,
            },
            cx,
        );
    }

    pub fn drop_panel_tab(
        &mut self,
        source: PanelId,
        tab: PanelTab,
        target: PanelDrop,
        cx: &mut Context<Self>,
    ) {
        let size = self.target_zone_size(&target);
        match self.shell.layout.drop_tab(
            &source,
            &tab,
            &target,
            size,
            sf_ui_kit::time::Instant::now(),
        ) {
            Ok(destination) => {
                self.shell.focused_panel = Some(destination);
                if self
                    .shell
                    .layout
                    .panel(&source)
                    .is_some_and(|panel| panel.tabs.is_empty())
                {
                    self.schedule_empty_close(source, cx);
                }
                self.refresh_feature_activation(cx);
                cx.notify();
            }
            Err(()) => {
                self.status = "この位置にはタブを配置できません".into();
                cx.notify();
            }
        }
    }
}
