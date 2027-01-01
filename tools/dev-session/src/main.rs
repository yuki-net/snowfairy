use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    time::{SystemTime, UNIX_EPOCH},
};

use connect::{
    ARG_INVITE_URL, argument_value, has_flag, uses_host_file, wait_for_host_file,
    wait_for_invite_url, without_option,
};

mod connect;

const MODE_USAGE: &str = "起動モードを指定してください: desktop / host / desktop-hot-reload";
const MODE_DESKTOP: &str = "desktop";
const MODE_HOST: &str = "host";
const MODE_DESKTOP_HOT_RELOAD: &str = "desktop-hot-reload";
const CARGO: &str = "cargo";
const CARGO_ENV: &str = "CARGO";
const CARGO_BUILD: &str = "build";
const CARGO_LOCKED: &str = "--locked";
const CARGO_TARGET_DIR: &str = "--target-dir";
const CARGO_TARGET: &str = "--target";
const CARGO_PROFILE: &str = "--profile";
const CARGO_PACKAGE: &str = "--package";
const CARGO_PACKAGE_SHORT: &str = "-p";
const CARGO_BINS: &str = "--bins";
const PACKAGE_APP_DESKTOP: &str = "sf-app-desktop";
const PACKAGE_HOST_WEB: &str = "sf-host-web";
const PACKAGE_HOST: &str = "sf-host";
const PACKAGE_EXTENSION_WORKER: &str = "sf-extension-worker";
const DEV_BUILD_DIR: &str = "target/dev-build";
const DEV_SESSIONS_DIR: &str = "target/dev-sessions";
const DEV_BUNDLED_COMPONENTS_DIR: &str = "target/dev-bundled-components";
const EXTENSION_SIGNING_KEY: &str = "target/dev-state/extension-signing-key";
const DEV_BUNDLE_HELPER: &str = "tools/extensions/dev_bundle.py";
const SESSION_BIN_DIR: &str = "bin";
const SESSION_HOSTS_DIR: &str = "hosts";
const SESSION_STATE_DIR: &str = "state";
const HOST_CERTIFICATE_FILE: &str = "host.der";
const BINARY_DESKTOP: &str = "snowfairy";
const BINARY_HOST: &str = "snowfairy-host";
const BINARY_EXTENSION_HOST: &str = "lapis-extension-host";
const ENV_DEV_BUNDLED_REFRESH: &str = "SNOWFAIRY_DEV_BUNDLED_REFRESH";
const ARG_WORKSPACE: &str = "--workspace";
const ARG_CERTIFICATE: &str = "--certificate";
const ARG_STATE_DIRECTORY: &str = "--state-directory";
const ARG_LOCAL_HOST_DIRECTORY: &str = "--local-host-directory";
const ARG_LOCAL_HOST_EXECUTABLE: &str = "--local-host-executable";
const ARG_OPEN_INVITE: &str = "--open-invite";
const TARGET_DIR: &str = "target";
const HOT_RELOAD_DX: &str = "target/dx-fixed0710/bin/dx.exe";
const HOT_RELOAD_LOCK: &str = "target/hot-reload.lock";
const HOT_RELOAD_PROFILE: &str = "hot-reload";
const WINDOWS_TARGET: &str = "x86_64-pc-windows-msvc";
const PLATFORM_WINDOWS: &str = "windows";
const OPTION_FALSE: &str = "false";
const BUNDLED_SOURCES: [&str; 1] = ["crates/sf-host/bundled"];
const HOT_RELOAD_BUILD_ARGUMENTS: &[&str] = &[
    CARGO_BUILD,
    CARGO_LOCKED,
    CARGO_TARGET_DIR,
    TARGET_DIR,
    CARGO_TARGET,
    WINDOWS_TARGET,
    CARGO_PROFILE,
    HOT_RELOAD_PROFILE,
    CARGO_PACKAGE,
    PACKAGE_HOST,
    CARGO_PACKAGE,
    PACKAGE_EXTENSION_WORKER,
    CARGO_BINS,
];
const DX_ARGUMENTS: &[&str] = &[
    "serve",
    "--platform",
    PLATFORM_WINDOWS,
    CARGO_TARGET,
    WINDOWS_TARGET,
    "--hot-patch",
    "--interactive",
    OPTION_FALSE,
    "--open",
    OPTION_FALSE,
    CARGO_PACKAGE,
    PACKAGE_APP_DESKTOP,
    "--features",
    HOT_RELOAD_PROFILE,
    CARGO_PROFILE,
    HOT_RELOAD_PROFILE,
];

/// 起動するもの。インストール版の Desktop / Host 起動を再現するためのモード。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Desktop,
    Host,
    DesktopHotReload,
}

/// 起動モードに応じて Host、Desktop、Hot Reload のいずれかを起動する。
fn run() -> Result<i32, Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or("worktree root is unavailable")?;
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    let (mode, arguments) = mode(&arguments)?;
    if mode == Mode::DesktopHotReload {
        return hot_reload(root, arguments);
    }
    // Host モードは Desktop を起動しないため、Host だけをビルドする。
    let cargo = env::var_os(CARGO_ENV).unwrap_or_else(|| CARGO.into());
    let build = Command::new(cargo)
        .current_dir(root)
        .args(build_arguments(mode))
        .status()?;
    if !build.success() {
        return Ok(build.code().unwrap_or(1));
    }

    #[cfg(windows)]
    let job = job::SessionJob::new()?;
    let session = create_session(&root.join(DEV_SESSIONS_DIR))?;
    let bin = session.join(SESSION_BIN_DIR);
    fs::create_dir(&bin)?;
    copy_binary(root, &bin, BINARY_HOST)?;
    copy_binary(root, &bin, BINARY_EXTENSION_HOST)?;
    let status = if mode == Mode::Host {
        let mut host = Command::new(bin.join(binary_name(BINARY_HOST)));
        host.current_dir(root)
            .arg(ARG_WORKSPACE)
            .arg(root)
            .arg(ARG_CERTIFICATE)
            .arg(session.join(HOST_CERTIFICATE_FILE))
            .args(arguments);
        eprintln!(
            "Host session: {}",
            session.file_name().unwrap().to_string_lossy()
        );
        host.status()?
    } else {
        // Web ページは Host とは別プロセスの `snowfairy-web` で起動するため、ここでは
        // Host と同じ session には配置しない（docs/dev.md を参照）。
        let desktop = copy_binary(root, &bin, BINARY_DESKTOP)?;
        let hosts = argument_value(arguments, ARG_LOCAL_HOST_DIRECTORY)?
            .map(PathBuf::from)
            .unwrap_or_else(|| session.join(SESSION_HOSTS_DIR));
        // Host を別の Run で起動する場合は、招待 URL が現れるまで待ってから接続する。
        let invite_url = wait_for_invite_url(root, arguments)?;
        let arguments = without_option(arguments, ARG_INVITE_URL);
        let remote = uses_host_file(&arguments) || invite_url.is_some();
        if !remote {
            prepare_extensions(root, &session, &hosts)?;
        }
        wait_for_host_file(root, &arguments)?;
        eprintln!(
            "Desktop session: {}",
            session.file_name().unwrap().to_string_lossy()
        );
        let mut command = Command::new(desktop);
        command.env(ENV_DEV_BUNDLED_REFRESH, "1");
        command
            .current_dir(root)
            .arg(ARG_STATE_DIRECTORY)
            .arg(session.join(SESSION_STATE_DIR));
        // Host に接続するときは Host 側の Workspace を開くため、ローカルの --workspace は渡さない。
        if !remote && !has_flag(&arguments, ARG_WORKSPACE) {
            command.arg(ARG_WORKSPACE).arg(root);
        }
        if !arguments.iter().any(|arg| arg == ARG_LOCAL_HOST_DIRECTORY) {
            command.arg(ARG_LOCAL_HOST_DIRECTORY).arg(hosts);
        }
        if let Some(url) = &invite_url {
            command.arg(ARG_OPEN_INVITE).arg(url);
        }
        // 利用者が後置した指定が優先される。
        command.args(&arguments).status()?
    };
    #[cfg(windows)]
    job.disarm()?;
    Ok(status.code().unwrap_or(1))
}

/// 起動モードに応じた Cargo のビルド引数を返す。
fn build_arguments(mode: Mode) -> Vec<&'static str> {
    let mut arguments = vec![CARGO_BUILD, CARGO_LOCKED, CARGO_TARGET_DIR, DEV_BUILD_DIR];
    if mode == Mode::Desktop {
        arguments.extend([CARGO_PACKAGE_SHORT, PACKAGE_APP_DESKTOP]);
    }
    arguments.extend([CARGO_PACKAGE_SHORT, PACKAGE_HOST]);
    if mode == Mode::Desktop {
        arguments.extend([CARGO_PACKAGE_SHORT, PACKAGE_HOST_WEB]);
    }
    arguments.extend([CARGO_PACKAGE_SHORT, PACKAGE_EXTENSION_WORKER, CARGO_BINS]);
    arguments
}

/// 先頭のモード名から起動モードを決め、アプリへ渡す引数を返す。
fn mode(arguments: &[OsString]) -> Result<(Mode, &[OsString]), Box<dyn std::error::Error>> {
    let Some(name) = arguments.first() else {
        return Err(MODE_USAGE.into());
    };
    let mode = if name == MODE_DESKTOP {
        Mode::Desktop
    } else if name == MODE_HOST {
        Mode::Host
    } else if name == MODE_DESKTOP_HOT_RELOAD {
        Mode::DesktopHotReload
    } else {
        return Err(MODE_USAGE.into());
    };
    Ok((mode, &arguments[1..]))
}

fn binary_name(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

fn prepare_extensions(
    root: &Path,
    session: &Path,
    hosts: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let extension_roots: Vec<PathBuf> = BUNDLED_SOURCES
        .iter()
        .map(|name| root.join(name))
        .filter(|path| path.is_dir())
        .collect();
    if extension_roots.is_empty() {
        // テスト用の隔離 worktree には拡張ソースが無い。Client が空の保存先を
        // 参照できるようディレクトリだけを用意する。
        fs::create_dir_all(hosts)?;
        return Ok(());
    }
    let dev_bundle = root.join(DEV_BUNDLE_HELPER);
    if !dev_bundle.is_file() {
        return Err(format!(
            "development extension helper is missing: {}",
            dev_bundle.display()
        )
        .into());
    }
    let python = if cfg!(windows) { "python" } else { "python3" };
    let mut command = Command::new(python);
    command
        .current_dir(root)
        .args(["-m", "tools.extensions.dev_bundle"]);
    for extension_root in &extension_roots {
        command.arg(extension_root);
    }
    let status = command
        .arg(session)
        .arg(root.join(DEV_BUNDLED_COMPONENTS_DIR))
        .arg("--hosts")
        .arg(hosts)
        .arg("--key-file")
        .arg(root.join(EXTENSION_SIGNING_KEY))
        .status()?;
    if !status.success() {
        return Err("開発用拡張の準備に失敗しました".into());
    }
    Ok(())
}

/// Desktop を修正版 dx で Hot Reload 起動する。Windows x64 専用。
fn hot_reload(root: &Path, arguments: &[OsString]) -> Result<i32, Box<dyn std::error::Error>> {
    #[cfg(not(windows))]
    {
        let _ = (root, arguments);
        eprintln!("Hot Reload 起動は Windows 専用です。");
        Ok(1)
    }
    #[cfg(windows)]
    {
        // dx は --args= を空白で分割するため、空白を含む利用者引数は渡せない。
        if arguments
            .iter()
            .any(|argument| argument.to_string_lossy().chars().any(char::is_whitespace))
        {
            eprintln!("Hot Reload の引数に空白は使用できません。");
            return Ok(1);
        }
        let dx = root.join(HOT_RELOAD_DX);
        if !dx.is_file() {
            eprintln!("修正版 dx がありません。docs/dev.md の Hot Reload 準備を参照してください。");
            return Ok(1);
        }
        // dx の app 出力は worktree で共有されるため、同時に1つだけ起動する。
        let _lock = open_hot_reload_lock(&root.join(HOT_RELOAD_LOCK))?;
        let job = job::SessionJob::new()?;
        // dx は Desktop だけをビルドし、起動時に app 出力先を削除する。
        // Host は Cargo の安定した出力先へビルドし、session へ複製して渡す。
        let build = Command::new(env::var_os(CARGO_ENV).unwrap_or_else(|| CARGO.into()))
            .current_dir(root)
            .args(HOT_RELOAD_BUILD_ARGUMENTS)
            .status();
        let built = match build {
            Ok(status) if status.success() => root
                .join(TARGET_DIR)
                .join(WINDOWS_TARGET)
                .join(HOT_RELOAD_PROFILE)
                .join(binary_name(BINARY_HOST)),
            Ok(status) => {
                eprintln!("Local Host のビルドに失敗したため、Hot Reload を開始しません。");
                return Ok(status.code().unwrap_or(1));
            }
            Err(error) => {
                eprintln!("Local Host のビルドを開始できません: {error}");
                return Ok(1);
            }
        };
        let session = create_session(&root.join(DEV_SESSIONS_DIR))?;
        let bin = session.join(SESSION_BIN_DIR);
        fs::create_dir(&bin)?;
        let host = bin.join(binary_name(BINARY_HOST));
        fs::copy(&built, &host)?;
        let extension_host_name = binary_name(BINARY_EXTENSION_HOST);
        fs::copy(
            built
                .parent()
                .ok_or("Host build directory is unavailable")?
                .join(&extension_host_name),
            bin.join(&extension_host_name),
        )?;
        let hosts = argument_value(arguments, ARG_LOCAL_HOST_DIRECTORY)?
            .map(PathBuf::from)
            .unwrap_or_else(|| session.join(SESSION_HOSTS_DIR));
        // Desktop と同じく、Host を別の Run で起動していれば招待 URL を待ってから接続する。
        let invite_url = wait_for_invite_url(root, arguments)?;
        let arguments = without_option(arguments, ARG_INVITE_URL);
        let remote = uses_host_file(&arguments) || invite_url.is_some();
        if !remote {
            prepare_extensions(root, &session, &hosts)?;
        }
        wait_for_host_file(root, &arguments)?;
        // dx は --args= を空白で分割するため、worktree ルートからの相対パスを使う。
        let state = relative(root, &session.join(SESSION_STATE_DIR))?;
        let executable = relative(root, &host)?;
        let mut app_arguments =
            format!("{ARG_STATE_DIRECTORY} {state} {ARG_LOCAL_HOST_EXECUTABLE} {executable}");
        // Host に接続するときは Host 側の Workspace を開くため、ローカルの --workspace は渡さない。
        if !remote && !has_flag(&arguments, ARG_WORKSPACE) {
            app_arguments.push_str(&format!(" {ARG_WORKSPACE} ."));
        }
        // Desktop と同じ既定にそろえる。利用者が後置した指定が優先される。
        if !arguments
            .iter()
            .any(|argument| argument == ARG_LOCAL_HOST_DIRECTORY)
        {
            app_arguments.push_str(&format!(
                " {ARG_LOCAL_HOST_DIRECTORY} {}",
                relative(root, &hosts)?
            ));
        }
        if let Some(url) = &invite_url {
            app_arguments.push_str(&format!(" {ARG_OPEN_INVITE} {url}"));
        }
        for argument in &arguments {
            app_arguments.push(' ');
            app_arguments.push_str(&argument.to_string_lossy());
        }
        eprintln!(
            "Hot Reload session: {}",
            session.file_name().unwrap().to_string_lossy()
        );
        let mut command = Command::new(&dx);
        command.env(ENV_DEV_BUNDLED_REFRESH, "1");
        let status = command
            .current_dir(root)
            .args(DX_ARGUMENTS)
            .arg(format!("--args={app_arguments}"))
            .status();
        job.disarm()?;
        match status {
            Ok(status) => Ok(status.code().unwrap_or(1)),
            Err(error) => {
                eprintln!("修正版 dx を起動できません: {error}");
                Ok(1)
            }
        }
    }
}

#[cfg(windows)]
fn open_hot_reload_lock(path: &Path) -> Result<fs::File, Box<dyn std::error::Error>> {
    use std::os::windows::fs::OpenOptionsExt;

    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(path)
        .map_err(|error| {
            format!("Hot Reload を開始できません。既に起動中か確認してください: {error}").into()
        })
}

#[cfg(windows)]
fn relative(root: &Path, path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let path = path
        .strip_prefix(root)
        .map_err(|_| "path is outside the worktree")?;
    Ok(path.to_string_lossy().into_owned())
}

fn create_session(parent: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(parent)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    for index in 0..100 {
        let path = parent.join(format!("{}-{timestamp}-{index}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "session directory is unavailable",
    ))
}

fn copy_binary(root: &Path, destination: &Path, name: &str) -> io::Result<PathBuf> {
    let filename = binary_name(name);
    let destination = destination.join(&filename);
    fs::copy(
        root.join(DEV_BUILD_DIR).join("debug").join(filename),
        &destination,
    )?;
    Ok(destination)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(error) => {
            eprintln!("開発sessionを開始できません: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
mod job;

#[cfg(test)]
mod tests;
