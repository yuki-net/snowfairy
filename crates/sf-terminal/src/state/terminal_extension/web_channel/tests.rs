//! `WebTerminalChannel` の test。fake wire と手動 executor で actor を決定的に進める。

use super::*;
use futures::executor::LocalPool;
use sf_protocol::terminal::{TerminalProfile, TerminalProfiles};
use std::cell::Cell;
use std::collections::HashMap;
use std::task::{Poll, Waker};

type Handler = Box<dyn FnMut(&TerminalRequest) -> Result<TerminalResponse, String>>;

struct FakeWire {
    caller: Option<String>,
    current: Cell<bool>,
    requests: RefCell<Vec<TerminalRequest>>,
    handler: RefCell<Handler>,
}

impl FakeWire {
    fn new(
        caller: Option<&str>,
        handler: impl FnMut(&TerminalRequest) -> Result<TerminalResponse, String> + 'static,
    ) -> Rc<Self> {
        Rc::new(Self {
            caller: caller.map(str::to_owned),
            current: Cell::new(true),
            requests: RefCell::new(Vec::new()),
            handler: RefCell::new(Box::new(handler)),
        })
    }

    fn requests(&self) -> Vec<TerminalRequest> {
        self.requests.borrow().clone()
    }

    fn count(&self, matches: impl Fn(&TerminalRequest) -> bool) -> usize {
        self.requests()
            .iter()
            .filter(|request| matches(request))
            .count()
    }

    fn set_current(&self, current: bool) {
        self.current.set(current);
    }
}

impl WebTerminalWire for FakeWire {
    fn request(&self, request: TerminalRequest) -> BoxFuture<'_, Result<TerminalResponse, String>> {
        self.requests.borrow_mut().push(request.clone());
        let result = (self.handler.borrow_mut())(&request);
        Box::pin(async move { result })
    }

    fn caller_id(&self) -> Option<String> {
        self.caller.clone()
    }

    fn is_current(&self) -> bool {
        self.current.get()
    }
}

/// 手動で進める時計。tick 1 回で待機中の actor が 1 回分進む。
#[derive(Clone)]
struct Clock {
    inner: Rc<ClockInner>,
}

struct ClockInner {
    generation: Cell<u64>,
    wakers: RefCell<Vec<Waker>>,
}

impl Clock {
    fn new() -> Self {
        Self {
            inner: Rc::new(ClockInner {
                generation: Cell::new(0),
                wakers: RefCell::new(Vec::new()),
            }),
        }
    }

    fn wait(&self) -> BoxFuture<'static, ()> {
        let target = self.inner.generation.get() + 1;
        let inner = self.inner.clone();
        Box::pin(futures_util::future::poll_fn(move |cx| {
            if inner.generation.get() >= target {
                Poll::Ready(())
            } else {
                inner.wakers.borrow_mut().push(cx.waker().clone());
                Poll::Pending
            }
        }))
    }

    fn tick(&self) {
        self.inner.generation.set(self.inner.generation.get() + 1);
        for waker in self.inner.wakers.borrow_mut().drain(..) {
            waker.wake();
        }
    }
}

struct Harness {
    pool: Rc<RefCell<LocalPool>>,
    clock: Clock,
}

impl Harness {
    fn new() -> Self {
        Self {
            pool: Rc::new(RefCell::new(LocalPool::new())),
            clock: Clock::new(),
        }
    }

    fn driver(&self) -> WebChannelDriver {
        let spawner = Rc::new(RefCell::new(self.pool.borrow().spawner()));
        let clock = self.clock.clone();
        WebChannelDriver {
            spawn: Rc::new(move |future| {
                use futures_util::task::LocalSpawnExt;
                drop(spawner.borrow().spawn_local(future));
            }),
            wait: Rc::new(move |_millis| clock.wait()),
        }
    }

    fn channel(&self, wire: Rc<dyn WebTerminalWire>) -> WebTerminalChannel {
        WebTerminalChannel::new(WebChannelConfig {
            wire,
            driver: self.driver(),
            workspace_id: ApiWorkspaceId::try_new("workspace-1").unwrap(),
            display_root: PathBuf::from("/Snowfairy Host"),
            validate_sessions: |sessions| {
                if sessions.len() > 64 {
                    return Err("Terminal session 一覧が不正です".into());
                }
                Ok(())
            },
        })
    }

    /// spawn 済みの actor を全て停まるまで進める。
    fn run(&self) {
        self.pool.borrow_mut().run_until_stalled();
    }

    /// 時計を 1 回進めて actor を 1 歩進める。
    fn tick(&self) {
        self.clock.tick();
        self.pool.borrow_mut().run_until_stalled();
    }
}

fn attached_snapshot(id: &str, revision: u64, text: &str) -> TerminalSnapshot {
    let mut snapshot = TerminalSnapshot::empty(
        TerminalId::new(id),
        PathBuf::from("."),
        TerminalStatus::Running,
        TerminalSize::new(8, 2),
    );
    snapshot.revision = revision;
    snapshot.screen.rows[0].cells[0].text = text.to_owned();
    snapshot
}

fn delta_event(revision: u64, text: &str) -> TerminalEvent {
    let mut row = sf_protocol::terminal::TerminalRow::empty(8);
    row.cells[0].text = text.to_owned();
    TerminalEvent::Delta(sf_protocol::terminal::TerminalDelta {
        revision,
        size: TerminalSize::new(8, 2),
        changed_rows: vec![sf_protocol::terminal::TerminalRowUpdate { row: 0, value: row }],
        cursor: Default::default(),
        modes: Default::default(),
        scrollback: None,
    })
}

/// 端末ごとに Host ID を割り当てる fake wire。
fn scripted_wire(host_ids: &[&str]) -> Rc<FakeWire> {
    let mut started: HashMap<String, u64> = HashMap::new();
    let host_ids: Vec<String> = host_ids.iter().map(|id| id.to_string()).collect();
    FakeWire::new(None, move |request| match request {
        TerminalRequest::StartProfile { .. } => {
            let host_id = host_ids
                .get(started.len())
                .cloned()
                .unwrap_or_else(|| "host-x".into());
            started.insert(host_id.clone(), 0);
            Ok(TerminalResponse::Started {
                id: TerminalId::new(host_id),
            })
        }
        TerminalRequest::Attach { id, .. } => Ok(TerminalResponse::Attached {
            snapshot: attached_snapshot(id.as_str(), 1, "attached"),
        }),
        _ => Ok(TerminalResponse::Completed),
    })
}


include!("channel_event_tests.rs");
