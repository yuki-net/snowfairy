//! `snowfairy://` を OS へ登録する。
//!
//! 招待リンクをクリックで開けるようにするのが目的。登録は利用者の領域（Windows は
//! HKCU、Linux は `~/.local/share/applications`、macOS はアプリバンドル）にだけ書き、
//! 管理者権限を要求しない。

use std::path::Path;

/// 招待リンクの scheme。`sf_protocol::wire` と同じ値を使う。
const SCHEME: &str = "snowfairy";

/// 実行中のバイナリをこの scheme の担当として登録する。既に登録済みなら何もしない。
pub(super) fn ensure_registered() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    register(&exe)
}

#[cfg(target_os = "windows")]
fn register(exe: &Path) -> Result<(), String> {
    let command = windows_command(exe);
    let base = format!(r"HKCU\Software\Classes\{SCHEME}");
    run(
        "reg",
        &["add", &base, "/ve", "/d", "URL:Snowfairy Protocol", "/f"],
    )?;
    run("reg", &["add", &base, "/v", "URL Protocol", "/d", "", "/f"])?;
    run(
        "reg",
        &[
            "add",
            &format!(r"{base}\shell\open\command"),
            "/ve",
            "/d",
            &command,
            "/f",
        ],
    )
}

#[cfg(target_os = "linux")]
fn register(exe: &Path) -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|_| "HOME がありません".to_owned())?;
    let directory = Path::new(&home).join(".local/share/applications");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let entry = directory.join(format!("{SCHEME}.desktop"));
    std::fs::write(&entry, linux_entry(exe)).map_err(|error| error.to_string())?;
    run(
        "xdg-mime",
        &[
            "default",
            &format!("{SCHEME}.desktop"),
            &format!("x-scheme-handler/{SCHEME}"),
        ],
    )
}

#[cfg(target_os = "macos")]
fn register(exe: &Path) -> Result<(), String> {
    // macOS はバンドルの Info.plist に宣言が要る。実行中の .app へ追記する。
    let Some(bundle) = bundle_root(exe) else {
        return Err("アプリバンドルの外からは登録できません".to_owned());
    };
    let plist = bundle.join("Contents/Info.plist");
    let present = std::process::Command::new("plutil")
        .args(["-extract", "CFBundleURLTypes", "raw", "-o", "-"])
        .arg(&plist)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    if present {
        return Ok(());
    }
    run(
        "plutil",
        &[
            "-insert",
            "CFBundleURLTypes",
            "-json",
            macos_url_types(),
            plist.to_string_lossy().as_ref(),
        ],
    )
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
fn register(_exe: &Path) -> Result<(), String> {
    Err("この OS では招待リンクの登録に対応していません".to_owned())
}

#[cfg(not(target_os = "macos"))]
fn run(program: &str, arguments: &[&str]) -> Result<(), String> {
    let status = std::process::Command::new(program)
        .args(arguments)
        .status()
        .map_err(|error| format!("{program} を実行できません: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} が失敗しました: {status}"))
    }
}

/// Windows の `shell\open\command` に書く値。
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn windows_command(exe: &Path) -> String {
    format!("\"{}\" --open-invite \"%1\"", exe.display())
}

/// Linux の `.desktop` に書く内容。
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn linux_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Snowfairy\n\
         Exec=\"{}\" --open-invite %u\n\
         MimeType=x-scheme-handler/{SCHEME};\n\
         NoDisplay=true\n\
         Terminal=false\n",
        exe.display()
    )
}

/// macOS の `CFBundleURLTypes` に書く JSON。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn macos_url_types() -> &'static str {
    r#"[{"CFBundleURLName":"snowfairy","CFBundleURLSchemes":["snowfairy"]}]"#
}

/// 実行パスから `.app` の根を求める。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn bundle_root(exe: &Path) -> Option<std::path::PathBuf> {
    let mut current = exe;
    while let Some(parent) = current.parent() {
        if parent
            .extension()
            .is_some_and(|extension| extension == "app")
        {
            return Some(parent.to_path_buf());
        }
        current = parent;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_command_passes_the_link_as_an_argument() {
        let command = windows_command(Path::new(r"C:\Program Files\Snowfairy\snowfairy.exe"));
        assert_eq!(
            command,
            r#""C:\Program Files\Snowfairy\snowfairy.exe" --open-invite "%1""#
        );
    }

    #[test]
    fn linux_entry_declares_the_scheme_handler() {
        let entry = linux_entry(Path::new("/opt/snowfairy/snowfairy"));
        assert!(entry.contains("Exec=\"/opt/snowfairy/snowfairy\" --open-invite %u"));
        assert!(entry.contains("MimeType=x-scheme-handler/snowfairy;"));
    }

    #[test]
    fn scheme_matches_the_invite_link() {
        assert!(sf_protocol::wire::INVITE_SCHEME.starts_with(&format!("{SCHEME}://")));
    }

    #[test]
    fn macos_url_types_contains_the_scheme() {
        assert!(macos_url_types().contains("\"snowfairy\""));
    }
}
