use super::*;

#[test]
fn host_invite_url_matches_the_running_host() {
    let directory = tempfile::tempdir().unwrap();
    let certificate = directory.path().join("host.der");
    let invite_url = directory.path().join("dev").join("desktop.url");

    // 指定しない起動では招待 URL を書かない。
    let mut command = Command::new(env!("CARGO_BIN_EXE_snowfairy-host"));
    command
        .arg("--workspace")
        .arg(directory.path())
        .arg("--certificate")
        .arg(&certificate)
        .arg("--listen")
        .arg("127.0.0.1:0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut process = HostProcess(command.spawn().unwrap());
    let mut input = process.0.stdin.take().unwrap();
    let mut output = BufReader::new(process.0.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    line.clear();
    output.read_line(&mut line).unwrap();
    assert!(!invite_url.exists());
    writeln!(input, "quit").unwrap();
    input.flush().unwrap();
    wait_for_exit(&mut process.0);

    let mut command = Command::new(env!("CARGO_BIN_EXE_snowfairy-host"));
    command
        .arg("--workspace")
        .arg(directory.path())
        .arg("--certificate")
        .arg(&certificate)
        .arg("--replace-certificate")
        .arg("--listen")
        .arg("127.0.0.1:0")
        .arg("--invite-url")
        .arg(&invite_url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut process = HostProcess(command.spawn().unwrap());
    let mut input = process.0.stdin.take().unwrap();
    let mut output = BufReader::new(process.0.stdout.take().unwrap());
    let mut startup = String::new();
    output.read_line(&mut startup).unwrap();
    let address = startup
        .split_whitespace()
        .find_map(|value| value.strip_prefix("address="))
        .unwrap()
        .parse::<std::net::SocketAddr>()
        .unwrap();
    let mut commands = String::new();
    output.read_line(&mut commands).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !invite_url.is_file() {
        assert!(Instant::now() < deadline, "招待 URL が書かれません");
        std::thread::sleep(Duration::from_millis(20));
    }
    let (fingerprint, token) = read_invite_url(&invite_url, address);
    let mut digest = Sha256::new();
    digest.update(std::fs::read(&certificate).unwrap());
    assert_eq!(fingerprint, format!("{:x}", digest.finalize()));
    assert_eq!(token.len(), 64);

    writeln!(input, "quit").unwrap();
    input.flush().unwrap();
    wait_for_exit(&mut process.0);
    assert!(!invite_url.exists(), "正常終了で招待 URL を消す");

    // 再起動すると前回の token を置き換える。
    let mut command = Command::new(env!("CARGO_BIN_EXE_snowfairy-host"));
    command
        .arg("--workspace")
        .arg(directory.path())
        .arg("--certificate")
        .arg(&certificate)
        .arg("--replace-certificate")
        .arg("--listen")
        .arg("127.0.0.1:0")
        .arg("--invite-url")
        .arg(&invite_url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut process = HostProcess(command.spawn().unwrap());
    let mut input = process.0.stdin.take().unwrap();
    let mut output = BufReader::new(process.0.stdout.take().unwrap());
    let mut startup = String::new();
    output.read_line(&mut startup).unwrap();
    let address = startup
        .split_whitespace()
        .find_map(|value| value.strip_prefix("address="))
        .unwrap()
        .parse::<std::net::SocketAddr>()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !invite_url.is_file() {
        assert!(Instant::now() < deadline, "招待 URL が書き直されません");
        std::thread::sleep(Duration::from_millis(20));
    }
    let (_, replaced) = read_invite_url(&invite_url, address);
    assert_ne!(token, replaced);
    writeln!(input, "quit").unwrap();
    input.flush().unwrap();
    wait_for_exit(&mut process.0);
    assert!(!invite_url.exists());
}

/// 招待 URL が指す接続先と、証明書の指紋・token を返す。
fn read_invite_url(path: &std::path::Path, address: std::net::SocketAddr) -> (String, String) {
    let body = std::fs::read_to_string(path).unwrap();
    let link = body.trim_end_matches(['\r', '\n']);
    assert!(!link.contains(['\r', '\n']), "招待 URL は 1 行で書く");
    let invite = InviteFragment::parse(link).unwrap();
    assert_eq!(invite.host(), address.to_string());
    assert_eq!(invite.token().len(), INVITE_TOKEN_HEX_LEN);
    (invite.sha256().to_owned(), invite.token().to_owned())
}
