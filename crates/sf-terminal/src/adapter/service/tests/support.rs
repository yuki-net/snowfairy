use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sf_host_platform::process::pty::LocalPtyService;
use sf_protocol::terminal::{
    TerminalEvent, TerminalId, TerminalInput, TerminalKey, TerminalKeyEvent, TerminalOutput,
    TerminalProfileId, TerminalRevision, TerminalScreen, TerminalSize,
};

use crate::adapter::LocalTerminalHost;
use crate::adapter::service::TerminalService;

/// 入力経路が通ったかを見るための echo。
const NEEDLE_READY: &str = "snowfairy-ready";

#[cfg(windows)]
pub(super) fn host() -> LocalTerminalHost {
    LocalTerminalHost::with_shell(
        Arc::new(LocalPtyService::default()),
        "cmd.exe",
        vec!["/D".to_owned()],
    )
}

#[cfg(unix)]
pub(super) fn host() -> LocalTerminalHost {
    LocalTerminalHost::with_shell(Arc::new(LocalPtyService::default()), "/bin/sh", Vec::new())
}

/// 配信された状態変化。接続中の全 Client が受け取る同じ列。
pub(super) type Published = Arc<Mutex<Vec<TerminalOutput>>>;

pub(super) fn service() -> (TerminalService, Published) {
    let published: Published = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&published);
    let service = TerminalService::new(
        host(),
        Arc::new(move |output| sink.lock().expect("published lock").push(output)),
    );
    (service, published)
}

/// 1 つの Terminal 分の配信を順に取り出す。
pub(super) fn take(published: &Published, id: &TerminalId) -> Vec<TerminalEvent> {
    let mut published = published.lock().expect("published lock");
    let mut events = Vec::new();
    published.retain(|output| {
        if &output.terminal_id == id {
            events.push(output.event.clone());
            false
        } else {
            true
        }
    });
    events
}

#[cfg(windows)]
pub(super) fn profile() -> Option<TerminalProfileId> {
    Some(TerminalProfileId::new("cmd"))
}

#[cfg(unix)]
pub(super) fn profile() -> Option<TerminalProfileId> {
    None
}

pub(super) struct Screen {
    pub(super) model: TerminalScreen,
    pub(super) revision: TerminalRevision,
}

impl Screen {
    pub(super) fn new(columns: u16, rows: u16) -> Self {
        Self {
            model: TerminalScreen::empty(TerminalSize::new(columns, rows)),
            revision: 0,
        }
    }

    pub(super) fn apply(&mut self, events: &[TerminalEvent]) {
        for event in events {
            match event {
                TerminalEvent::Delta(delta) if delta.revision == self.revision + 1 => {
                    self.model.apply_delta(delta).unwrap();
                    self.revision = delta.revision;
                }
                TerminalEvent::Snapshot(snapshot) if snapshot.revision >= self.revision => {
                    self.model = snapshot.screen.clone();
                    self.revision = snapshot.revision;
                }
                _ => {}
            }
        }
    }
}

pub(super) fn wait_until(
    published: &Published,
    id: &TerminalId,
    screen: &mut Screen,
    needle: &str,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        screen.apply(&take(published, id));
        if screen.model.plain_text().contains(needle) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 配信を `screen` へ流しながら、条件に合う event が現れるまで待つ。
///
/// `wait_for` は文字だけを見るため、`Owner` のような state の変化はこちらで拾う。
pub(super) fn wait_for_event(
    published: &Published,
    id: &TerminalId,
    screen: &mut Screen,
    matches: impl Fn(&TerminalEvent) -> bool,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        let mut found = false;
        for event in take(published, id) {
            if matches(&event) {
                found = true;
            }
            screen.apply(&[event]);
        }
        if found {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(super) fn wait_for(published: &Published, id: &TerminalId, screen: &mut Screen, needle: &str) {
    if wait_until(published, id, screen, needle, Duration::from_secs(10)) {
        return;
    }
    panic!(
        "terminal output did not contain {needle:?}: {:?}",
        screen.model.plain_text()
    );
}

/// ConPTY は接続直後に端末へ問い合わせる。応答が返るまで入力は捨てられるため、
/// 最初の出力（shell の banner か prompt）を待ってから入力を送る。
pub(super) fn wait_ready(published: &Published, id: &TerminalId, screen: &mut Screen) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        screen.apply(&take(published, id));
        if !screen.model.plain_text().trim().is_empty() {
            return;
        }
        assert!(Instant::now() < deadline, "terminal did not become ready");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(super) fn type_line(service: &TerminalService, caller: &str, id: &TerminalId, line: &str) {
    service
        .input(
            "workspace-1",
            caller,
            id,
            &TerminalInput::Text(line.to_owned()),
        )
        .unwrap();
    service
        .input(
            "workspace-1",
            caller,
            id,
            &TerminalInput::Key(TerminalKeyEvent {
                key: TerminalKey::Enter,
                modifiers: Default::default(),
            }),
        )
        .unwrap();
}

/// 入力が PTY へ届く状態になるまで待つ。
///
/// ConPTY は接続直後の入力を捨てることがあるため、banner を見ただけでは足りない。
/// 捨てられたかどうかは echo でしか分からないので、ここでだけ送り直す。ここを通した後の
/// 検証用の入力は 1 回だけ送り、取りこぼしを再送で隠さない。
pub(super) fn wait_for_input(
    service: &TerminalService,
    published: &Published,
    id: &TerminalId,
    screen: &mut Screen,
) {
    for _ in 0..5 {
        type_line(service, "client-a", id, "echo snowfairy-ready");
        if wait_until(published, id, screen, NEEDLE_READY, Duration::from_secs(3)) {
            return;
        }
    }
    panic!(
        "terminal did not accept input: {:?}",
        screen.model.plain_text()
    );
}
