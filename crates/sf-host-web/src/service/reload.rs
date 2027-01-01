use std::path::Path;

pub(crate) const RELOAD_EVENT_PATH: &str = "/__reload";
pub(crate) const RELOAD_SCRIPT_PATH: &str = "/__reload.js";
pub(crate) const RELOAD_EVENT_NAME: &str = "reload";

pub(crate) fn reload_script_source() -> String {
    format!(
        "new EventSource(\"{RELOAD_EVENT_PATH}\").addEventListener(\"{RELOAD_EVENT_NAME}\", () => location.reload());"
    )
}

/// 開発時だけ再読み込み用のスクリプトを差し込む。
pub(crate) fn inject_reload(html: &str, watch: bool) -> String {
    if !watch {
        return html.to_owned();
    }
    let script = format!("<script type=\"module\" src=\"{RELOAD_SCRIPT_PATH}\"></script>");
    match html.rfind("</body>") {
        Some(index) => format!("{}{}{}", &html[..index], script, &html[index..]),
        None => format!("{html}{script}"),
    }
}

/// ビルド自身が書き出す生成物で再ビルドが連鎖しないようにする。
pub(crate) fn is_relevant(path: &Path) -> bool {
    !path.components().any(|component| {
        matches!(
            component.as_os_str().to_str(),
            Some("generated" | "dist" | "node_modules")
        )
    })
}
