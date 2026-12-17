use std::sync::Arc;
use std::sync::atomic::Ordering;

use gpui::{Modifiers, TestAppContext};
use sf_protocol::extension_ui::CORE_OWNER;
use sf_protocol::terminal::TerminalId;

use super::support::*;
use crate::view::features::terminal::TerminalFeatureEvent;
use crate::view::features::terminal::widget::*;

#[gpui::test]
fn declared_context_menu_applies_session_conditions(cx: &mut TestAppContext) {
    let (feature, _visual) = open_feature(cx, &Arc::new(StubBackend::default()));
    let _ = _visual;
    feature.update(cx, |feature, _| {
        let menu = crate::view::features::terminal::widget::menu::resolved(feature);
        assert!(menu.validate(CORE_OWNER).is_ok());
        // 新しいタブ + 拡大/縮小/全体表示 + Host の端末を探す。
        assert_eq!(menu.visible_items(&feature.menu_context()).len(), 10);
        let new = menu
            .items
            .iter()
            .find(|item| item.id == "snowfairy.core.terminal.menu.new")
            .expect("new tab item must be declared");
        assert!(new.enabled.matches(&feature.menu_context()));
        feature.terminals.push(snapshot("terminal-0"));
        feature.selected = Some(TerminalId::new("terminal-0"));
        let context = feature.menu_context();
        assert!(new.enabled.matches(&context) && new.visibility.matches(&context));
    });
}

#[gpui::test]
fn context_menu_command_emits_the_declared_action(cx: &mut TestAppContext) {
    let backend = Arc::new(StubBackend::default());
    let (feature, visual) = open_feature(cx, &backend);
    let requested = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = requested.clone();
    let observed = feature.clone();
    let observer = visual.update(|_, cx| {
        cx.new(|cx| {
            let subscription = cx.subscribe(&observed, move |_: &mut Observer, _, event, _| {
                if matches!(event, TerminalFeatureEvent::NewTabRequested) {
                    counted.set(counted.get() + 1);
                }
            });
            Observer {
                _subscription: subscription,
            }
        })
    });
    feature.update(visual, |feature, cx| {
        feature.terminals.push(snapshot("terminal-0"));
        feature.selected = Some(TerminalId::new("terminal-0"));
        feature.context_menu = Some(());
        feature.context_anchor = Some(gpui::point(gpui::px(8.0), gpui::px(8.0)));
        cx.notify();
    });
    draw(visual);
    let item = visual
        .debug_bounds("snowfairy.core.terminal.menu.new")
        .expect("declared menu item must be drawn");
    visual.simulate_click(item.center(), Modifiers::none());
    visual.run_until_parked();
    assert_eq!(requested.get(), 1);
    feature.read_with(visual, |feature, _| assert!(feature.context_menu.is_none()));
    drop(observer);
}

struct Observer {
    _subscription: gpui::Subscription,
}

impl gpui::Render for Observer {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        div()
    }
}

#[gpui::test]
fn terminate_dialog_confirms_with_enter(cx: &mut TestAppContext) {
    let backend = Arc::new(StubBackend::default());
    let (feature, visual) = open_feature(cx, &backend);
    feature.update(visual, |feature, cx| {
        feature.terminals.push(snapshot("terminal-0"));
        feature.selected = Some(TerminalId::new("terminal-0"));
        feature.confirm_terminate(cx);
        cx.notify();
    });
    draw(visual);
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(backend.terminated.load(Ordering::Relaxed), 1);
    feature.read_with(visual, |feature, _| assert!(feature.dialog.is_none()));
}

#[gpui::test]
fn terminate_dialog_cancels_with_escape(cx: &mut TestAppContext) {
    let backend = Arc::new(StubBackend::default());
    let (feature, visual) = open_feature(cx, &backend);
    feature.update(visual, |feature, cx| {
        feature.terminals.push(snapshot("terminal-0"));
        feature.selected = Some(TerminalId::new("terminal-0"));
        feature.confirm_terminate(cx);
        cx.notify();
    });
    draw(visual);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert_eq!(backend.terminated.load(Ordering::Relaxed), 0);
    feature.read_with(visual, |feature, _| assert!(feature.dialog.is_none()));
}
#[gpui::test]
fn resolved_menu_appends_profile_and_attach_items(cx: &mut TestAppContext) {
    let (feature, _) = open_feature(cx, &Arc::new(StubBackend::default()));
    feature.update(cx, |feature, _| {
        feature.profiles = sf_protocol::terminal::TerminalProfiles::new(
            vec![sf_protocol::terminal::TerminalProfile {
                id: sf_protocol::terminal::TerminalProfileId::new("pwsh"),
                name: "PowerShell".into(),
                program: "pwsh".into(),
                args: Vec::new(),
                env: Default::default(),
            }],
            Some(sf_protocol::terminal::TerminalProfileId::new("pwsh")),
        );
        feature.default_profile = Some(sf_protocol::terminal::TerminalProfileId::new("pwsh"));
        feature.discovered.push(snapshot("host-1"));
        feature.discovered.push(snapshot("host-2"));
        let menu = crate::view::features::terminal::widget::menu::resolved(feature);
        let found = menu
            .items
            .iter()
            .find(|item| item.id.contains(".profile.pwsh"))
            .unwrap();
        assert_eq!((found.indent, found.selected), (1, true));
        assert!(found.command.is_some());
        let orders = menu.items.iter().map(|item| item.order).collect::<Vec<_>>();
        let mut unique = orders.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(orders.len(), unique.len(), "menu order must be unique");
        let attach = menu
            .items
            .iter()
            .find(|item| item.id.ends_with(".attach.host-2"))
            .unwrap();
        let terminate = menu
            .items
            .iter()
            .find(|item| item.id.ends_with(".menu.terminate"))
            .unwrap();
        assert!(attach.order < terminate.order);
    });
}
