use std::sync::mpsc;

#[cfg(not(target_family = "wasm"))]
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[cfg(not(target_family = "wasm"))]
const QUEUE_CAPACITY: usize = 64;
#[cfg(not(target_family = "wasm"))]
type Job<State> = Box<dyn FnOnce(&mut State) + Send>;

#[cfg(not(target_family = "wasm"))]
struct WorkerHandle<State> {
    sender: mpsc::SyncSender<Job<State>>,
    cancelled: Arc<AtomicBool>,
}

#[cfg(not(target_family = "wasm"))]
impl<State> Drop for WorkerHandle<State> {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

#[cfg(not(target_family = "wasm"))]
pub struct ClientWorker<State> {
    handle: Arc<WorkerHandle<State>>,
}

#[cfg(not(target_family = "wasm"))]
impl<State> Clone for ClientWorker<State> {
    fn clone(&self) -> Self {
        Self {
            handle: self.handle.clone(),
        }
    }
}

#[cfg(not(target_family = "wasm"))]
impl<State: Send + 'static> ClientWorker<State> {
    pub fn new(mut state: State) -> Self {
        let (sender, receiver) = mpsc::sync_channel::<Job<State>>(QUEUE_CAPACITY);
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = cancelled.clone();
        std::thread::spawn(move || {
            while let Ok(job) = receiver.recv() {
                if worker_cancelled.load(Ordering::Acquire) {
                    break;
                }
                job(&mut state);
            }
        });
        Self {
            handle: Arc::new(WorkerHandle { sender, cancelled }),
        }
    }

    pub fn request<Output: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut State) -> Result<Output, String> + Send + 'static,
    ) -> mpsc::Receiver<Result<Output, String>> {
        match self.try_request(operation) {
            Ok(receiver) => receiver,
            Err(error) => {
                let (sender, receiver) = mpsc::channel();
                let _ = sender.send(Err(error));
                receiver
            }
        }
    }

    pub fn try_request<Output: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut State) -> Result<Output, String> + Send + 'static,
    ) -> Result<mpsc::Receiver<Result<Output, String>>, String> {
        let (sender, receiver) = mpsc::channel();
        let job = Box::new(move |state: &mut State| {
            let _ = sender.send(operation(state));
        });
        if let Err(error) = self.handle.sender.try_send(job) {
            let message = match error {
                mpsc::TrySendError::Full(_) => "Client の処理待ちが上限に達しました",
                mpsc::TrySendError::Disconnected(_) => "Client worker が終了しています",
            };
            return Err(message.to_owned());
        }
        Ok(receiver)
    }
}

#[cfg(target_family = "wasm")]
pub struct ClientWorker<State> {
    state: std::rc::Rc<std::cell::RefCell<State>>,
}

#[cfg(target_family = "wasm")]
impl<State> Clone for ClientWorker<State> {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
        }
    }
}

#[cfg(target_family = "wasm")]
impl<State: 'static> ClientWorker<State> {
    pub fn new(state: State) -> Self {
        Self {
            state: std::rc::Rc::new(std::cell::RefCell::new(state)),
        }
    }

    pub fn request<Output: 'static>(
        &self,
        operation: impl FnOnce(&mut State) -> Result<Output, String> + 'static,
    ) -> mpsc::Receiver<Result<Output, String>> {
        match self.try_request(operation) {
            Ok(receiver) => receiver,
            Err(error) => {
                let (sender, receiver) = mpsc::channel();
                let _ = sender.send(Err(error));
                receiver
            }
        }
    }

    /// ブラウザーにはworker threadが無いため、同じthreadで実行して結果を返す。
    pub fn try_request<Output: 'static>(
        &self,
        operation: impl FnOnce(&mut State) -> Result<Output, String> + 'static,
    ) -> Result<mpsc::Receiver<Result<Output, String>>, String> {
        let (sender, receiver) = mpsc::channel();
        let result = operation(&mut self.state.borrow_mut());
        let _ = sender.send(result);
        Ok(receiver)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestToken {
    generation: u64,
    sequence: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditEpoch(u64);

pub struct EditChain {
    epoch: EditEpoch,
    broken: bool,
}

impl Default for EditChain {
    fn default() -> Self {
        Self {
            epoch: EditEpoch(0),
            broken: false,
        }
    }
}

impl EditChain {
    pub fn epoch(&self) -> EditEpoch {
        self.epoch
    }

    pub fn restart(&mut self) -> EditEpoch {
        self.epoch.0 = self
            .epoch
            .0
            .checked_add(1)
            .expect("Client edit epoch overflow");
        self.broken = false;
        self.epoch
    }

    pub fn apply<Output>(
        &mut self,
        epoch: EditEpoch,
        operation: impl FnOnce() -> Result<Output, String>,
    ) -> Result<Output, String> {
        if epoch != self.epoch || self.broken {
            return Err("先行する入力が失敗しました。未確定の入力を復旧してください".into());
        }
        let result = operation();
        if result.is_err() {
            self.broken = true;
        }
        result
    }
}

#[derive(Default)]
pub struct ResponseGate {
    generation: u64,
    issued: u64,
    applied: u64,
}

include!("response_gate.rs");
