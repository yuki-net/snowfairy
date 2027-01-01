use std::path::{Path, PathBuf};

use crate::{
    model::options::Options,
    service::reload::{inject_reload, is_relevant},
};

#[test]
fn defaults_match_the_documented_port_and_dist() {
    let options = Options::parse(&[]).unwrap();
    assert_eq!(options.listen.to_string(), "127.0.0.1:4733");
    assert_eq!(options.dist, PathBuf::from("web/dist"));
    assert!(!options.build);
    assert!(!options.watch);
}

#[test]
fn build_and_watch_flags_are_parsed() {
    let options = Options::parse(&[
        "--build".to_owned(),
        "--watch".to_owned(),
        "--listen".to_owned(),
        "127.0.0.1:5000".to_owned(),
        "--dist".to_owned(),
        "tmp/dist".to_owned(),
    ])
    .unwrap();
    assert!(options.build);
    assert!(options.watch);
    assert_eq!(options.listen.to_string(), "127.0.0.1:5000");
    assert_eq!(options.dist, PathBuf::from("tmp/dist"));
}

#[test]
fn generated_artifacts_do_not_trigger_rebuilds() {
    assert!(is_relevant(Path::new(
        "crates/sf-app-workbench/src/view/mod.rs"
    )));
    assert!(is_relevant(Path::new("crates/sf-app-web-wasm/src/lib.rs")));
    assert!(!is_relevant(Path::new(
        "web/src/generated/wasm/snowfairy_ui.js"
    )));
    assert!(!is_relevant(Path::new("web/dist/main.js")));
    assert!(!is_relevant(Path::new(
        "web/node_modules/typescript/lib/tsc.js"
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
    assert_eq!(options.listen.to_string(), "0.0.0.0:4733");
}
