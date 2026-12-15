use sf_protocol::wire::EventEnvelope;

pub trait BackendEventSink: Send + Sync + 'static {
    /// falseは購読を継続できず、Snapshot再同期が必要であることを表す。
    fn try_send(&self, event: EventEnvelope) -> bool;
}
