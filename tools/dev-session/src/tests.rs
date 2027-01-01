use super::*;

#[test]
fn last_host_directory_is_used_for_extension_trust() {
    let arguments = vec![
        OsString::from("--local-host-directory"),
        OsString::from("first"),
        OsString::from("--local-host-directory"),
        OsString::from("second"),
    ];
    assert_eq!(
        argument_value(&arguments, "--local-host-directory").unwrap(),
        Some("second".into())
    );
    assert!(argument_value(&["--local-host-directory".into()], "--local-host-directory").is_err());
}

#[test]
fn launcher_mode_is_the_first_argument_and_forwarded_arguments_follow() {
    assert!(mode(&[]).is_err());
    assert!(mode(&[OsString::from("--host-only")]).is_err());
    let arguments = vec![
        OsString::from("desktop"),
        OsString::from("--host"),
        OsString::from("target/dev-desktop/desktop.host"),
    ];
    let (resolved, forwarded) = mode(&arguments).unwrap();
    assert_eq!(resolved, Mode::Desktop);
    assert_eq!(
        forwarded,
        [
            OsString::from("--host"),
            OsString::from("target/dev-desktop/desktop.host"),
        ]
    );
    let host_arguments = [OsString::from("host")];
    let (resolved, forwarded) = mode(&host_arguments).unwrap();
    assert_eq!(resolved, Mode::Host);
    assert!(forwarded.is_empty());
    let hot_reload_arguments = [OsString::from("desktop-hot-reload")];
    let (resolved, forwarded) = mode(&hot_reload_arguments).unwrap();
    assert_eq!(resolved, Mode::DesktopHotReload);
    assert!(forwarded.is_empty());
}

#[test]
fn host_file_is_detected_from_the_arguments() {
    assert!(uses_host_file(&[
        OsString::from("--host"),
        OsString::from("target/dev-desktop/desktop.host"),
    ]));
    if env::var_os("SNOWFAIRY_HOST_FILE").is_none_or(|value| value.is_empty()) {
        assert!(!uses_host_file(&[]));
    }
}

/// 招待 URL は Desktop の `--open-invite` へ渡し、ファイル指定は転送しない。
#[test]
fn invite_url_file_is_replaced_by_the_open_invite_argument() {
    let base = env::temp_dir().join("snowfairy-dev-session-invite-url-tests");
    fs::create_dir_all(&base).unwrap();
    let url = "snowfairy://connect?host=127.0.0.1:4783&token=aa&sha256=bb";
    fs::write(base.join("desktop.url"), format!("{url}\r\n")).unwrap();
    let arguments = vec![
        OsString::from("--invite-url"),
        OsString::from("desktop.url"),
        OsString::from("--workspace"),
        OsString::from("repo"),
    ];
    assert_eq!(
        wait_for_invite_url(&base, &arguments).unwrap().as_deref(),
        Some(url)
    );
    assert_eq!(
        without_option(&arguments, "--invite-url"),
        vec![OsString::from("--workspace"), OsString::from("repo")]
    );
    // 指定が無ければ待たずにローカル Host を使う。
    assert_eq!(wait_for_invite_url(&base, &[]).unwrap(), None);
    fs::remove_file(base.join("desktop.url")).unwrap();
    fs::remove_dir(&base).unwrap();
}

#[test]
fn launcher_modes_are_explicit() {
    assert!(mode(&[]).is_err());
    assert!(mode(&[OsString::from("--hot-reload")]).is_err());
    let desktop = [OsString::from("desktop")];
    let host = [OsString::from("host")];
    let hot_reload = [OsString::from("desktop-hot-reload")];
    assert_eq!(mode(&desktop).unwrap().0, Mode::Desktop);
    assert_eq!(mode(&host).unwrap().0, Mode::Host);
    assert_eq!(mode(&hot_reload).unwrap().0, Mode::DesktopHotReload);
}

#[test]
fn sessions_never_reuse_host_or_binary_directories() {
    let base = create_session(&env::temp_dir().join("snowfairy-dev-session-tests")).unwrap();
    let first = create_session(&base).unwrap();
    let second = create_session(&base).unwrap();
    assert_ne!(first, second);
    assert_ne!(first.join("hosts"), second.join("hosts"));
    assert_ne!(first.join("bin"), second.join("bin"));
    fs::remove_dir(first).unwrap();
    fs::remove_dir(second).unwrap();
    fs::remove_dir(base).unwrap();
}
