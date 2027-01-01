//! Host へ繋ぐための引数と、Host が書く接続情報の待ち合わせ。
//!
//! Host は別の Run で起動できる。Desktop が Host より先に起動しても繋げるよう、待機は
//! launcher 側に閉じる。

use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

/// Host の起動を待てる程度にし、無いまま固まらない。
const HOST_FILE_TIMEOUT: Duration = Duration::from_secs(15);
const HOST_FILE_POLL: Duration = Duration::from_millis(100);
pub(super) const ARG_HOST: &str = "--host";
pub(super) const ARG_INVITE_URL: &str = "--invite-url";
pub(super) const ENV_HOST_FILE: &str = "SNOWFAIRY_HOST_FILE";

/// `--host` または SNOWFAIRY_HOST_FILE で Host に接続するかを返す。
pub(super) fn uses_host_file(arguments: &[OsString]) -> bool {
    has_flag(arguments, ARG_HOST)
        || env::var_os(ENV_HOST_FILE).is_some_and(|value| !value.is_empty())
}

/// 指定したフラグが引数に含まれるかを返す。
pub(super) fn has_flag(arguments: &[OsString], flag: &str) -> bool {
    arguments
        .iter()
        .any(|argument| argument.as_os_str() == OsStr::new(flag))
}

/// フラグの最後の値を返す。値が無ければエラー。
pub(super) fn argument_value(
    arguments: &[OsString],
    flag: &str,
) -> Result<Option<OsString>, String> {
    let mut found = None;
    let mut values = arguments.iter();
    while let Some(argument) = values.next() {
        if argument == flag {
            found = Some(
                values
                    .next()
                    .ok_or_else(|| format!("{flag} の値がありません"))?
                    .clone(),
            );
        }
    }
    Ok(found)
}

/// `flag` と続く値を取り除いた引数を返す。値の無い `flag` も落とす。
pub(super) fn without_option(arguments: &[OsString], flag: &str) -> Vec<OsString> {
    let mut kept = Vec::with_capacity(arguments.len());
    let mut values = arguments.iter();
    while let Some(argument) = values.next() {
        if argument == flag {
            values.next();
            continue;
        }
        kept.push(argument.clone());
    }
    kept
}

/// `--host` か SNOWFAIRY_HOST_FILE が指す保存済み profile の出現を待つ。
pub(super) fn wait_for_host_file(
    root: &Path,
    arguments: &[OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut path = None;
    let mut values = arguments.iter();
    while let Some(argument) = values.next() {
        if argument == ARG_HOST {
            path = values.next().map(PathBuf::from);
        }
    }
    let path = match path.or_else(|| env::var_os(ENV_HOST_FILE).map(PathBuf::from)) {
        Some(path) if !path.as_os_str().is_empty() => path,
        _ => return Ok(()),
    };
    let path = absolute(root, path);
    if path.exists() {
        return Ok(());
    }
    eprintln!("Host の接続情報を待っています: {}", path.display());
    wait_until(&path, "Host の接続情報が現れません")
}

/// `--invite-url` が指す招待 URL ファイルの出現を待ち、1 行の URL を読む。
///
/// Host は rename で置き換えるため、現れたファイルは書き終わっている。指定が無ければ
/// `None` を返し、Desktop はローカル Host を起動する。
pub(super) fn wait_for_invite_url(
    root: &Path,
    arguments: &[OsString],
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let Some(path) = argument_value(arguments, ARG_INVITE_URL)? else {
        return Ok(None);
    };
    if path.is_empty() {
        return Ok(None);
    }
    let path = absolute(root, PathBuf::from(path));
    if !path.exists() {
        eprintln!("Host の招待 URL を待っています: {}", path.display());
        wait_until(&path, "Host の招待 URL が現れません")?;
    }
    Ok(Some(fs::read_to_string(&path)?.trim().to_owned()))
}

fn absolute(root: &Path, path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        path
    } else {
        root.join(path)
    }
}

/// `path` が現れるまで待つ。無いまま固まらないよう期限を切る。
fn wait_until(path: &Path, missing: &str) -> Result<(), Box<dyn std::error::Error>> {
    let deadline = Instant::now() + HOST_FILE_TIMEOUT;
    while !path.exists() {
        if Instant::now() >= deadline {
            return Err(format!("{missing}: {}", path.display()).into());
        }
        thread::sleep(HOST_FILE_POLL);
    }
    Ok(())
}
