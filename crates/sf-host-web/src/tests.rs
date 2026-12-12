use super::*;

#[test]
fn defaults_match_the_documented_port_and_dist() {
    let options = Options::parse(&[]).unwrap();
    assert_eq!(options.listen.to_string(), "127.0.0.1:4747");
    assert_eq!(options.dist, PathBuf::from("apps/web/dist"));
    assert!(!options.dev);
}

#[test]
fn dev_flags_are_parsed() {
    let options = Options::parse(&[
        "--dev".to_owned(),
        "--listen".to_owned(),
        "127.0.0.1:5000".to_owned(),
        "--dist".to_owned(),
        "tmp/dist".to_owned(),
    ])
    .unwrap();
    assert!(options.dev);
    assert_eq!(options.listen.to_string(), "127.0.0.1:5000");
    assert_eq!(options.dist, PathBuf::from("tmp/dist"));
}

#[test]
fn generated_artifacts_do_not_trigger_rebuilds() {
    assert!(is_relevant(Path::new("crates/sf-app/src/ui/mod.rs")));
    assert!(is_relevant(Path::new(
        "external-extensions/git-contract/src/lib.rs"
    )));
    assert!(is_relevant(Path::new(
        "external-extensions/git-ui/src/lib.rs"
    )));
    assert!(is_relevant(Path::new(
        "external-extensions/git-state/src/lib.rs"
    )));
    assert!(is_relevant(Path::new("crates/sf-app-web-wasm/src/lib.rs")));
    assert!(!is_relevant(Path::new(
        "apps/web/src/generated/wasm/snowfairy_ui.js"
    )));
    assert!(!is_relevant(Path::new("apps/web/dist/main.js")));
    assert!(!is_relevant(Path::new(
        "apps/web/node_modules/typescript/lib/tsc.js"
    )));
}

#[test]
fn reload_script_is_only_injected_while_developing() {
    let html = "<html><body><main></main></body></html>";
    assert!(inject_reload(html, true).contains("/__reload.js"));
    assert_eq!(inject_reload(html, false), html);
}

#[test]
fn host_flag_binds_all_interfaces_on_the_same_port() {
    let options = Options::parse(&["--host".to_owned()]).unwrap();
    assert_eq!(options.listen.to_string(), "0.0.0.0:4747");
}
