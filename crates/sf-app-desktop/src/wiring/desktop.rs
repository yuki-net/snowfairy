//! Desktop（ネイティブ window）の起動 entry。

use sf_app_workbench::ui::{DesktopServices, InitialView};
use sf_editor::state::EditorSession;

/// Desktop のイベントループを開始し、最後の Window が閉じた後に終了する。
pub fn run(session: EditorSession, services: DesktopServices, initial_view: InitialView) {
    #[cfg(target_os = "windows")]
    crate::view::window_platform::install();
    sf_app_workbench::ui::init_tracing();
    sf_app_workbench::ui::desktop_application().run(move |cx| {
        sf_app_workbench::ui::initialize(cx, &services);
        sf_app_workbench::ui::open_desktop_window(session, services, initial_view, cx);
        sf_app_workbench::ui::on_last_window_closed(cx);
    });
}
