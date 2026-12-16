use super::*;

fn parse(arguments: &[&str]) -> (Option<OsString>, Vec<OsString>) {
    let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    parse_arguments(&arguments).expect("arguments")
}

#[test]
fn install_root_is_removed_from_forwarded_arguments() {
    let (root, forwarded) = parse(&["--install-root", "C:/snowfairy", "--workspace", "repo"]);
    assert_eq!(root, Some(OsString::from("C:/snowfairy")));
    assert_eq!(
        forwarded,
        vec![OsString::from("--workspace"), OsString::from("repo")]
    );
}

#[test]
fn install_root_can_be_an_equals_option() {
    let (root, forwarded) = parse(&["--install-root=/tmp/snowfairy", "--show-terminal"]);
    assert_eq!(root, Some(OsString::from("/tmp/snowfairy")));
    assert_eq!(forwarded, vec![OsString::from("--show-terminal")]);
}

#[test]
fn app_arguments_are_forwarded_unchanged() {
    let (root, forwarded) = parse(&["--host", "invitation.json", "--loopback"]);
    assert_eq!(root, None);
    assert_eq!(
        forwarded,
        vec![
            OsString::from("--host"),
            OsString::from("invitation.json"),
            OsString::from("--loopback")
        ]
    );
}

#[test]
fn install_root_without_a_value_is_an_error() {
    let arguments = [OsString::from("--install-root")];
    assert!(parse_arguments(&arguments).is_err());
}

#[test]
fn missing_pointer_does_not_guess_an_executable() {
    let root = tempfile::tempdir().expect("temp");
    assert!(launch(root.path(), &[]).is_err());
}

#[test]
fn corrupt_pointer_is_not_repaired() {
    let root = tempfile::tempdir().expect("temp");
    let pointer = adapter::layout::pointer_path(root.path());
    std::fs::write(&pointer, "not json").expect("pointer");
    assert!(launch(root.path(), &[]).is_err());
    assert_eq!(
        std::fs::read_to_string(&pointer).expect("pointer"),
        "not json"
    );
}

#[test]
fn missing_manifest_for_the_pointer_version_is_an_error() {
    let root = tempfile::tempdir().expect("temp");
    std::fs::create_dir_all(adapter::layout::version_dir(root.path(), "0.1.0").expect("dir"))
        .expect("mkdir");
    adapter::layout::write_pointer(root.path(), "0.1.0").expect("pointer");
    assert!(launch(root.path(), &[]).is_err());
}

#[test]
fn only_a_consented_version_may_apply_a_breaking_candidate() {
    let root = tempfile::tempdir().expect("temp");
    // 同意記録の無い候補は breaking の適用を許可しない。
    assert!(!apply_options_for(root.path(), "0.3.0").allow_breaking);
    // 同意を記録した version だけ許可する。
    std::fs::create_dir_all(adapter::generation::generation_dir(root.path(), 2)).expect("data");
    adapter::generation::record_consent(root.path(), "0.3.0", 2).expect("consent");
    assert!(apply_options_for(root.path(), "0.3.0").allow_breaking);
    assert!(!apply_options_for(root.path(), "0.3.1").allow_breaking);
}

/// 起動する本体へ、選択した install root を環境変数として渡す。
///
/// 親の環境変数が別の root を指していても、実行ファイルと data 世代・credential の
/// root を一致させる。
#[test]
fn the_child_process_receives_the_selected_install_root() {
    let install_root = std::env::temp_dir().join("snowfairy-install-root-fixture");
    let command = app_command(Path::new("snowfairy.exe"), &install_root, &[]);
    let received = command
        .get_envs()
        .find(|(name, _)| *name == std::ffi::OsStr::new(INSTALL_ROOT_ENV))
        .and_then(|(_, value)| value)
        .map(std::path::PathBuf::from);
    assert_eq!(received, Some(install_root));
}
