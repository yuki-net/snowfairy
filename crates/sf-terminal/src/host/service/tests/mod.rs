mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use sf_protocol::terminal::{TerminalEvent, TerminalSize};
use support::*;

use super::*;

#[test]
fn profiles_are_platform_specific_and_reject_unknown_ids() {
    let (service, _published) = service();
    let profiles = service.profiles_for("workspace-1", Path::new(".")).unwrap();
    assert!(!profiles.profiles.is_empty());
    let default = profiles.default.as_ref().expect("default profile is set");
    assert!(
        profiles.find(default).is_some(),
        "default must be published"
    );
    #[cfg(windows)]
    assert_eq!(default.as_str(), "powershell");
    #[cfg(unix)]
    assert_eq!(default.as_str(), "login-shell");
    assert!(
        service
            .start(
                "workspace-1",
                "client-a",
                Path::new("."),
                160,
                40,
                Some(&TerminalProfileId::new("missing")),
            )
            .is_err()
    );
}

#[test]
fn output_is_pushed_without_a_read_request() {
    let (service, published) = service();
    let id = service
        .start(
            "workspace-1",
            "client-a",
            Path::new("."),
            160,
            40,
            profile().as_ref(),
        )
        .unwrap();
    assert_eq!(
        service.list("workspace-1", Path::new(".")).unwrap().len(),
        1
    );
    assert!(
        service
            .list("workspace-2", Path::new("."))
            .unwrap()
            .is_empty()
    );

    let mut screen = Screen::new(160, 40);
    wait_ready(&published, &id, &mut screen);
    wait_for_input(&service, &published, &id, &mut screen);
    type_line(&service, "client-a", &id, "echo snowfairy-terminal-service");
    wait_for(&published, &id, &mut screen, "snowfairy-terminal-service");

    service.terminate("workspace-1", "client-a", &id).unwrap();
    assert!(
        service
            .list("workspace-1", Path::new("."))
            .unwrap()
            .is_empty()
    );
    assert!(service.attach("workspace-1", &id).is_err());
}

#[test]
fn every_window_can_type_and_the_last_one_drives_the_width() {
    let (service, published) = service();
    let id = service
        .start(
            "workspace-1",
            "client-a",
            Path::new("."),
            160,
            40,
            profile().as_ref(),
        )
        .unwrap();
    let mut screen = Screen::new(160, 40);
    wait_ready(&published, &id, &mut screen);
    wait_for_input(&service, &published, &id, &mut screen);

    // 入力は接続中の全 Session が行える。1 文字だけ送ると、ConPTY がそれを処理し終える
    // 前に次の行を送ったときに連結するため、行として送って出力まで待つ。
    type_line(&service, "client-b", &id, "echo snowfairy-owner");
    // 最後に入力した Session が画面サイズの優先権を得る。
    assert!(
        service
            .resize("workspace-1", "client-a", &id, 120, 30)
            .is_err()
    );
    assert!(
        wait_for_event(
            &published,
            &id,
            &mut screen,
            |event| matches!(event, TerminalEvent::Owner { owner: Some(owner) } if owner == "client-b"),
            Duration::from_secs(10),
        ),
        "the last typing session must take the size priority"
    );
    wait_for(&published, &id, &mut screen, "snowfairy-owner");

    // 優先権を持たない Session も入力でき、入力すると優先権が移る。
    type_line(&service, "client-a", &id, "echo snowfairy-shared");
    assert!(
        service
            .resize("workspace-1", "client-b", &id, 120, 30)
            .is_err()
    );
    assert!(
        wait_for_event(
            &published,
            &id,
            &mut screen,
            |event| matches!(event, TerminalEvent::Owner { owner: Some(owner) } if owner == "client-a"),
            Duration::from_secs(10),
        ),
        "typing must move the size priority"
    );
    wait_for(&published, &id, &mut screen, "snowfairy-shared");

    // resize の直後は ConPTY が入力行を捨てるため、入力を送る確認より後に置く。
    service
        .resize("workspace-1", "client-a", &id, 120, 30)
        .unwrap();
    let mut resized = false;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && !resized {
        for event in take(&published, &id) {
            if let TerminalEvent::Delta(delta) = &event
                && delta.size == TerminalSize::new(120, 30)
            {
                resized = true;
            }
            screen.apply(&[event]);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(resized, "resize must publish a delta with the new size");
    // 幅を変えても直前までの出力は残る。
    wait_for(&published, &id, &mut screen, "snowfairy-shared");
}

#[test]
fn attach_restores_the_screen_and_later_deltas_continue_from_it() {
    let (service, published) = service();
    let id = service
        .start(
            "workspace-1",
            "client-a",
            Path::new("."),
            160,
            40,
            profile().as_ref(),
        )
        .unwrap();
    let mut first = Screen::new(160, 40);
    wait_ready(&published, &id, &mut first);
    wait_for_input(&service, &published, &id, &mut first);
    // 切断後に復帰した Client は attach の snapshot を起点にする。
    let snapshot = service.attach("workspace-1", &id).unwrap();
    let mut second = Screen {
        model: snapshot.screen,
        revision: snapshot.revision,
    };
    type_line(&service, "client-a", &id, "echo snowfairy-restored");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let events = take(&published, &id);
        first.apply(&events);
        second.apply(&events);
        if first.model.plain_text().contains("snowfairy-restored")
            && second.model.plain_text().contains("snowfairy-restored")
        {
            break;
        }
        assert!(Instant::now() < deadline, "all sessions must see output");
        std::thread::sleep(Duration::from_millis(20));
    }
    service.release_session("client-a").unwrap();
    service.close_workspace("workspace-1").unwrap();
    assert!(
        service
            .list("workspace-1", Path::new("."))
            .unwrap()
            .is_empty()
    );
    assert!(service.attach("workspace-1", &id).is_err());
}

#[test]
fn active_terminals_are_scoped_to_their_working_directory() {
    let (service, _published) = service();
    let root = std::env::temp_dir();
    let id = service
        .start(
            "workspace-1",
            "client-a",
            &root,
            160,
            40,
            profile().as_ref(),
        )
        .unwrap();
    assert!(service.active_in(&root).unwrap());
    assert!(
        !service
            .active_in(&root.join("snowfairy-terminal-outside"))
            .unwrap()
    );
    service.terminate("workspace-1", "client-a", &id).unwrap();
    assert!(!service.active_in(&root).unwrap());
}
