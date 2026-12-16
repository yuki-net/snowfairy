//! 更新の同意画面と控えめな通知。
//!
//! 軸A（通常更新）は install の可否を尋ねず、「次回起動で適用される」ことだけを知らせる。
//! 軸B（`breaking: true`）は data 世代が変わるため、失う範囲を示して同意を取る。
//!
//! 状態は [`sf_app_core::client_state::UpdateWatch`] を購読して受け取り、操作は
//! [`sf_app_core::client_state::UpdateController`] だけを呼ぶ。通信・file 操作はアプリ側が持つ。

use gpui::{Context, FocusHandle, Focusable, Render, Window, div, prelude::*, px};
use sf_app_core::client_state::{UpdateController, UpdateStatus, UpdateWatch};

use crate::view::app::UpdaterHandle;
use sf_ui_kit::localization::Localizer;
use sf_ui_kit::{theme, tokens};

/// 更新の表示状態。Root が 1 つだけ持つ。
pub(crate) struct UpdateFeature {
    controller: std::sync::Arc<dyn UpdateController>,
    watch: UpdateWatch,
    status: UpdateStatus,
    locale: Localizer,
    settings_changed: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    /// 同意画面の focus。表示時に移し、キーボードだけで操作できるようにする。
    focus: FocusHandle,
    /// 同意画面へ focus を移した状態。表示ごとに 1 回だけ移す。
    focused: bool,
}

impl Focusable for UpdateFeature {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl UpdateFeature {
    pub(crate) fn new(updater: UpdaterHandle, cx: &mut Context<Self>) -> Self {
        let status = updater.watch.status();
        Self {
            controller: updater.controller.clone(),
            watch: updater.watch.clone(),
            status,
            locale: Localizer::bundled(),
            settings_changed: updater.settings_changed.clone(),
            focus: cx.focus_handle(),
            focused: false,
        }
        .subscribe(updater.interval, cx)
    }

    /// 同意画面の操作。Enter で同意、Escape で辞退する。
    fn consent_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        if self.consent().is_none() {
            return;
        }
        match event.keystroke.key.as_str() {
            "enter" => {
                cx.stop_propagation();
                self.controller.consent_breaking();
            }
            "escape" => {
                cx.stop_propagation();
                self.dismiss(cx);
            }
            _ => {}
        }
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.controller.dismiss_breaking();
        self.status = UpdateStatus::Idle;
        self.focused = false;
        cx.notify();
    }

    /// 更新方針の設定が変わったときに呼ぶ。変わっていなければ何もしない。
    pub(crate) fn settings_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(changed) = &self.settings_changed {
            changed();
        }
        self.status = self.watch.status();
        cx.notify();
    }

    /// 購読を開始し、起動時にもう一度確認する。失敗しても起動は止めない。
    fn subscribe(self, interval: std::time::Duration, cx: &mut Context<Self>) -> Self {
        let watch = self.watch.clone();
        // 購読は 1 回だけ登録し、同じ receiver で後続の状態を待つ。
        // 反復ごとに subscribe すると初期値を即座に受け取り、更新が無くても
        // 通知と background task を繰り返してしまう。receiver は Clone できないため
        // lock で共有し、待つ処理だけを background executor に渡す。
        let receiver = std::sync::Arc::new(std::sync::Mutex::new(watch.subscribe()));
        cx.spawn(async move |this, cx| {
            loop {
                let shared = receiver.clone();
                let notified = cx.background_executor().spawn(async move {
                    shared.lock().ok().and_then(|receiver| receiver.recv().ok())
                });
                let Some(status) = notified.await else {
                    return;
                };
                if this
                    .update(cx, |feature, cx| {
                        feature.status = status;
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
        // 起動時の確認と、セッション中の定期確認を同じ経路で回す。
        self.controller.check();
        let controller = self.controller.clone();
        cx.spawn(async move |_, cx| {
            loop {
                // Timer を直接 await する。background_executor の spawn は wasm では
                // Send を要求できず、UI thread の timer と混在できない。
                crate::view::timer::Timer::after(interval).await;
                let _ = cx;
                controller.check();
            }
        })
        .detach();
        self
    }

    pub(crate) fn set_locale(
        &mut self,
        locale: sf_protocol::localization::LocaleId,
        cx: &mut Context<Self>,
    ) {
        if self.locale.set_active(&locale) {
            cx.notify();
        }
    }
    pub(crate) fn set_locale_packs(
        &mut self,
        packs: &[sf_protocol::localization::LocalePack],
        locale: &sf_protocol::localization::LocaleId,
        cx: &mut Context<Self>,
    ) {
        let _ = self.locale.replace_external(packs);
        let _ = self.locale.set_active(locale);
        cx.notify();
    }

    fn t(&self, key: &str) -> String {
        self.locale
            .resolve(&sf_protocol::localization::MessageId::new(key))
    }

    /// 通知として出す状態か。同意画面は別に描画する。
    fn notice(&self) -> Option<(String, String)> {
        match &self.status {
            UpdateStatus::Staged {
                version,
                breaking: false,
            } => Some((
                self.t("update.notice.staged.title"),
                self.t("update.notice.staged.message")
                    .replace("{version}", version),
            )),
            UpdateStatus::Staged {
                version,
                breaking: true,
            } => Some((
                self.t("update.notice.breaking-staged.title"),
                self.t("update.notice.breaking-staged.message")
                    .replace("{version}", version),
            )),
            UpdateStatus::Available { version, .. } => Some((
                self.t("update.notice.available.title"),
                self.t("update.notice.available.message")
                    .replace("{version}", version),
            )),
            UpdateStatus::Idle
            | UpdateStatus::Checking
            | UpdateStatus::Breaking { .. }
            | UpdateStatus::Failed { .. } => None,
        }
    }

    /// 同意待ちの破壊的更新。失う範囲を明示する。
    fn consent(&self) -> Option<(&str, &str, u32)> {
        match &self.status {
            UpdateStatus::Breaking {
                version,
                notes_url,
                current_generation,
            } => Some((version, notes_url, *current_generation)),
            _ => None,
        }
    }
}

include!("update_render.rs");
