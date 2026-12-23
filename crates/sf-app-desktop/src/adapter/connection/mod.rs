use sf_host::BackendClient;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};
type Error = Box<dyn std::error::Error + Send + Sync>;

pub(crate) fn open_picker(directory: PathBuf) -> Result<(), String> {
    let mut command =
        std::process::Command::new(std::env::current_exe().map_err(|error| error.to_string())?);
    command
        .arg("--connect-host")
        .arg("--state-directory")
        .arg(directory);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command.spawn().map_err(|error| error.to_string())?;
    Ok(())
}

/// 招待リンクを渡して接続を開く。起動中のウィンドウはそのままにする。
pub(crate) fn open_invite(link: &str) -> Result<(), String> {
    let mut command =
        std::process::Command::new(std::env::current_exe().map_err(|error| error.to_string())?);
    command.arg("--open-invite").arg(link);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command.spawn().map_err(|error| error.to_string())?;
    Ok(())
}

pub(crate) struct Startup {
    pub backend: BackendClient,
    pub root: Option<PathBuf>,
    pub directory: PathBuf,
    pub connector_directory: PathBuf,
    /// Remote Host の表示情報。Local Host は接続後に解決する。
    pub connection: Option<sf_host::HostProfileInfo>,
}
impl Startup {
    pub fn open(arguments: &[OsString]) -> Result<Option<Self>, Error> {
        let directory = option(arguments, "--state-directory")?
            .map(PathBuf::from)
            .map(Ok)
            .unwrap_or_else(default_state_directory)?;
        let directory = if directory.is_absolute() {
            directory
        } else {
            std::env::current_dir()?.join(directory)
        };
        // 招待リンクは指紋だけを運ぶので、接続先の証明書を確かめてから繋ぐ。
        // 選択を求めずに接続を決めるため、picker より先に判定する。
        let invite_link =
            option(arguments, "--open-invite")?.map(|value| value.to_string_lossy().into_owned());
        // 接続先は CLI、環境変数の順に解決する。どちらも無ければローカルHostを起動する。
        let host_file = option(arguments, "--host")?.map(PathBuf::from).or_else(|| {
            std::env::var_os("SNOWFAIRY_HOST_FILE")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        });
        let host_file = if invite_link.is_some() {
            host_file
        } else if arguments.iter().any(|value| value == "--connect-host") {
            let chosen = rfd::FileDialog::new()
                .set_title("Hostの接続profileを開く")
                .set_directory(directory.join("hosts"))
                .add_filter("Host", &["host"])
                .pick_file();
            let Some(chosen) = chosen else {
                return Ok(None);
            };
            Some(chosen)
        } else {
            host_file
        };
        let remote = if let Some(link) = invite_link {
            Some(sf_host::open_invite_link(&link, &directory.join("hosts"))?)
        } else if let Some(path) = host_file {
            Some(sf_host::open_host_file(&path, &directory.join("hosts"))?)
        } else {
            None
        };
        if let Some((backend, root, profile)) = remote {
            remote_startup(&directory, backend, root, profile).map(Some)
        } else {
            let hosts_directory = local_hosts_directory(arguments, &directory)?;
            let backend = match local_host_executable(arguments)? {
                Some(executable) => BackendClient::local(executable, hosts_directory),
                None => BackendClient::local_in(hosts_directory)?,
            };
            Ok(Some(Self {
                backend,
                root: None,
                connector_directory: directory.clone(),
                directory,
                connection: None,
            }))
        }
    }
}
/// 保存済み profile から起動する。招待リンクからの初回接続と同じ入口を使う。
fn remote_startup(
    directory: &Path,
    backend: BackendClient,
    root: PathBuf,
    profile: PathBuf,
) -> Result<Startup, Error> {
    eprintln!("Host接続profile: {}", profile.display());
    let connection = sf_host::host_profile_info(&profile)?;
    let connector_directory = directory.to_owned();
    let directory = directory
        .join("views")
        .join(profile.file_stem().ok_or("Host profile名が不正です")?);
    Ok(Startup {
        backend,
        root: Some(root),
        directory,
        connector_directory,
        connection: Some(connection),
    })
}

fn option<'a>(arguments: &'a [OsString], name: &str) -> Result<Option<&'a OsString>, Error> {
    match arguments.iter().rposition(|value| value == name) {
        Some(index) => Ok(Some(
            arguments
                .get(index + 1)
                .filter(|value| !value.to_string_lossy().starts_with("--"))
                .ok_or("optionに値がありません")?,
        )),
        None => Ok(None),
    }
}

mod hosts;
mod state_directory;

use hosts::{local_host_executable, local_hosts_directory};
use state_directory::default_state_directory;

#[cfg(test)]
mod tests;
