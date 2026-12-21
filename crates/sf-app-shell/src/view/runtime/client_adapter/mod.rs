//! GPUI の Context への橋渡し。worker と snapshot の本体は `sf-app-core`。

use gpui::Context;

pub use sf_app_core::state::runtime::client_worker::{
    ClientWorker, EditChain, EditEpoch, ResponseGate,
};
pub use sf_app_core::state::runtime::snapshot::{ClientSnapshot, FileRow};

/// worker の結果を待つ処理を GPUI の Entity へつなぐ。
pub trait ClientWorkerSubmit<State> {
    fn submit<Entity: 'static, Output: Send + 'static>(
        &self,
        cx: &mut Context<Entity>,
        operation: impl FnOnce(&mut State) -> Result<Output, String> + Send + 'static,
        complete: impl FnOnce(&mut Entity, Result<Output, String>, &mut Context<Entity>) + 'static,
    ) -> Result<(), String>;
}

impl<State: Send + 'static> ClientWorkerSubmit<State> for ClientWorker<State> {
    fn submit<Entity: 'static, Output: Send + 'static>(
        &self,
        cx: &mut Context<Entity>,
        operation: impl FnOnce(&mut State) -> Result<Output, String> + Send + 'static,
        complete: impl FnOnce(&mut Entity, Result<Output, String>, &mut Context<Entity>) + 'static,
    ) -> Result<(), String> {
        let receiver = self.try_request(operation)?;
        // worker thread の結果をブロックせずに待つ。16ms 間隔のポーリングは行わない。
        let reply = cx
            .background_executor()
            .spawn(async move { receiver.recv() });
        cx.spawn(async move |this, cx| {
            let result = match reply.await {
                Ok(result) => result,
                Err(_) => Err("Client workerが終了しました".to_owned()),
            };
            let _ = this.update(cx, |entity, cx| complete(entity, result, cx));
        })
        .detach();
        Ok(())
    }
}
