use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{
    Error, INSTALL_ROOT_ENV, INSTALL_ROOT_FLAG, Result, adapter::layout, apply_pending,
    install_root,
};

/// launcher の実体。staging を適用して本体を起動し、終了 code を返す。
pub fn run(arguments: Vec<OsString>) -> Result<u8> {
    let (requested_root, forwarded) = parse_arguments(&arguments)?;
    let requested_root = requested_root.unwrap_or_else(|| install_root().into_os_string());
    let root = absolute(Path::new(&requested_root))?;
    // 更新の失敗は起動を妨げない。原因だけ残して現行版の起動へ進む。
    if let Err(error) = apply_pending(&root) {
        eprintln!("launcher: 更新を適用しません: {error}");
    }
    launch(&root, &forwarded)
}

/// 本体を起動する command を組み立てる。
///
/// 起動する本体にも同じ install root を渡す。親の環境変数が別の root を指していても、
/// 実行ファイルと data 世代・credential の root を一致させる。
pub(crate) fn app_command(executable: &Path, root: &Path, arguments: &[OsString]) -> Command {
    let mut command = Command::new(executable);
    command.args(arguments).env(INSTALL_ROOT_ENV, root);
    command
}

/// pointer の version を起動する。install 未完了や pointer の破損は、勝手に直さず停止する。
pub fn launch(root: &Path, arguments: &[OsString]) -> Result<u8> {
    let version = layout::read_pointer(root)?.ok_or_else(|| {
        Error::new(format!(
            "install が完了していません ({} がありません)。docs/releases.md の install を実行してください",
            layout::pointer_path(root).display()
        ))
    })?;
    if !layout::installed_version_matches(root, &version)? {
        return Err(Error::new(format!(
            "versions/{version}/ の manifest が pointer と一致しません。docs/releases.md の復旧手順を確認してください"
        )));
    }
    let executable = layout::app_executable(root, &version)?;
    if !executable.is_file() {
        return Err(Error::new(format!(
            "起動する本体がありません: {}。改名前の version は起動できません。docs/releases.md を確認してください",
            executable.display()
        )));
    }
    let status = app_command(&executable, root, arguments)
        .status()
        .map_err(|error| {
            Error::new(format!(
                "起動できません ({}): {error}",
                executable.display()
            ))
        })?;
    Ok(status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .unwrap_or(1))
}

/// `--install-root` を取り除いた引数を、アプリへそのまま渡す。
///
/// 値の無い `--install-root` は、既定の root へ黙って落とさず error にする。
pub(crate) fn parse_arguments(arguments: &[OsString]) -> Result<(Option<OsString>, Vec<OsString>)> {
    let mut install_root = None;
    let mut forwarded = Vec::with_capacity(arguments.len());
    let mut iterator = arguments.iter();
    while let Some(argument) = iterator.next() {
        if argument == OsStr::new(INSTALL_ROOT_FLAG) {
            install_root = Some(
                iterator
                    .next()
                    .cloned()
                    .ok_or_else(|| Error::new("--install-root に値がありません"))?,
            );
        } else if let Some(value) = argument
            .to_str()
            .and_then(|value| value.strip_prefix("--install-root="))
        {
            install_root = Some(OsString::from(value));
        } else {
            forwarded.push(argument.clone());
        }
    }
    Ok((install_root, forwarded))
}

fn absolute(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    Ok(std::env::current_dir()?.join(path))
}
