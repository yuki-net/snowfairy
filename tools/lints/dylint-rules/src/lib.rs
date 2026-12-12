#![feature(rustc_private)]
#![warn(unused_extern_crates)]

//! HIR が要る検査だけを置く dylint ライブラリ。実装（`src/`）と UI テスト（`fixtures/`）が
//! ルールの正本で、カタログは持たない。

extern crate rustc_errors;
extern crate rustc_hir;
extern crate rustc_lint;
extern crate rustc_session;
extern crate rustc_span;

dylint_linting::dylint_library!();

mod boundary_no_raw_rpc_in_view;
mod stale_async_write;
mod ui_no_notify_in_render;
mod ui_thread_blocking_io;

#[unsafe(no_mangle)]
pub fn register_lints(sess: &rustc_session::Session, store: &mut rustc_lint::LintStore) {
    dylint_linting::init_config(sess);
    store.register_lints(&[
        ui_thread_blocking_io::UI_THREAD_BLOCKING_IO,
        stale_async_write::STALE_ASYNC_WRITE,
        ui_no_notify_in_render::UI_NO_NOTIFY_IN_RENDER,
        boundary_no_raw_rpc_in_view::BOUNDARY_NO_RAW_RPC_IN_VIEW,
    ]);
    dylint_linting::__register_late_lint_pass!(store, |_| {
        Box::new(ui_thread_blocking_io::UiThreadBlockingIo::default())
    });
    dylint_linting::__register_late_lint_pass!(store, |_| {
        Box::new(stale_async_write::StaleAsyncWrite::default())
    });
    dylint_linting::__register_late_lint_pass!(store, |_| {
        Box::new(ui_no_notify_in_render::UiNoNotifyInRender::default())
    });
    dylint_linting::__register_late_lint_pass!(store, |_| {
        Box::new(boundary_no_raw_rpc_in_view::BoundaryNoRawRpcInView::default())
    });
}
