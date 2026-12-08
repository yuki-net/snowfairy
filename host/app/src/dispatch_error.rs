//! 拡張の dispatch 失敗を client 向けの固定文言へ写す。
//!
//! 拡張は `{"kind": "...", "message": "<stderr や絶対 path>"}` を返す。
//! message は Host 内部の診断にだけ使い、wire の detail には出さない。
//! `remote_handler` から切り出した。振り分け本体の意味は変えない。

/// 拡張のエラー文字列を client 向けの固定文言へ写す。
pub(super) fn public_dispatch_error(message: &str) -> String {
    let kind = serde_json::from_str::<serde_json::Value>(message)
        .ok()
        .and_then(|value| {
            value
                .get("kind")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        });
    match kind.as_deref() {
        Some("not_repository") => "対象はリポジトリではありません".to_owned(),
        Some("conflict") => "操作が競合しています".to_owned(),
        Some("invalid_output") => "拡張の応答が不正です".to_owned(),
        Some("forbidden") => "この操作は承認されていません".to_owned(),
        Some("io") => "操作に失敗しました".to_owned(),
        Some(_) => "拡張の操作に失敗しました".to_owned(),
        // Host が作った固定文言だけをそのまま返す。拡張が返した kind の無い文言には
        // 診断情報が混ざり得るため、Client へは渡さない。
        None if HOST_MESSAGES.contains(&message) => message.to_owned(),
        None => "拡張の操作に失敗しました".to_owned(),
    }
}

/// Host 自身が作る dispatch の失敗文言。拡張の応答はここに含めない。
const HOST_MESSAGES: &[&str] = &[
    "path を解決できる拡張がありません",
    "拡張の resource 応答が不正です",
    "拡張の resource path が不正です",
    "拡張の resource path がディレクトリではありません",
    "拡張が Workspace 外の resource を返しました",
    "拡張が Workspace そのものを resource として返しました",
    "resource を破棄する拡張が path を解決できません",
    "拡張が dispatch 契約を宣言していません",
    "拡張ホストが停止しています",
    "reserved extension operation",
    "invalid extension payload",
    "workspace not registered",
];

#[cfg(test)]
mod tests {
    use super::public_dispatch_error;

    #[test]
    fn extension_error_details_are_not_forwarded() {
        let leaked = r#"{"kind":"io","message":"C:\\secret\\repo: fatal: not a git repository"}"#;
        let public = public_dispatch_error(leaked);
        assert_eq!(public, "操作に失敗しました");
        assert!(!public.contains("secret"));

        assert_eq!(
            public_dispatch_error(
                r#"{"kind":"forbidden","message":"workspace.git.read is not approved"}"#
            ),
            "この操作は承認されていません"
        );
        // Host 自身の固定文言はそのまま返す。
        assert_eq!(
            public_dispatch_error("拡張が dispatch 契約を宣言していません"),
            "拡張が dispatch 契約を宣言していません"
        );
        // 拡張が返した kind の無い文言は、診断情報ごと伏せる。
        let leaked = r"extension trapped at C:\secret\repo";
        assert_eq!(public_dispatch_error(leaked), "拡張の操作に失敗しました");
    }
}
