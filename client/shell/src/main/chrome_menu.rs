use super::*;
use client_ui_kit::components::{Menu, MenuEntry, MenuItemSpec};
use protocol_types::extension_ui::ChromeSurface;

/// バーやパネルの外側を右クリックしたときの項目。
///
/// 項目の出し入れと並べ替えだけをカスタマイズ画面で行い、表示のオンオフは設定の
/// 「レイアウト」ページへ置く。右クリックはカスタマイズ画面を開く入口だけを持つ。
const CHROME_MENU_CUSTOMIZE: (&str, &str) = ("view.customize", "chrome-menu-customize");

/// 面の右クリックを面の操作メニューへ繋ぐ。ヘッダー・フッター・パネルのタブ列・
/// 外側レールのどれもこの 1 か所だけを使い、右クリックで直接カスタマイズを開かない。
pub(super) fn chrome_menu_handler(
    surface: ChromeSurface,
    cx: &Context<Shell>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
        this.open_chrome_menu(surface, event.position, cx);
    })
}

impl Shell {
    /// バー・パネル・レールの右クリックから、面の操作メニューを開く。
    pub(super) fn open_chrome_menu(
        &mut self,
        surface: ChromeSurface,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.chrome_menu = Some((surface, anchor));
        self.shell.header_menu_open = false;
        self.shell.workspace_menu_open = false;
        self.shell.settings_menu_open = false;
        cx.notify();
    }

    pub(super) fn render_chrome_menu(
        &self,
        (surface, anchor): (ChromeSurface, Point<Pixels>),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (label, debug_id) = CHROME_MENU_CUSTOMIZE;
        let spec = MenuItemSpec {
            id: debug_id.into(),
            label: self.t(label).into(),
            shortcut: None,
            icon: None,
            enabled: true,
            selected: false,
            indent: 0,
            tree: None,
            submenu: false,
            separator_before: false,
        };
        let entries = vec![MenuEntry::new(spec, cx, |row| {
            row.debug_selector(move || debug_id.into())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.chrome_menu = None;
                    this.open_chrome_customizer(surface, cx);
                    cx.notify();
                }))
                .into_any_element()
        })];
        client_ui_kit::components::floating_tree(anchor, point(px(0.), px(0.))).child(
            div()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.chrome_menu = None;
                    cx.notify();
                }))
                .child(
                    Menu::new("chrome-context-menu", entries).debug_selector("chrome-context-menu"),
                ),
        )
    }
}
