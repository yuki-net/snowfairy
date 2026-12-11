use super::*;

pub(super) fn install_handlers(
    socket: &WebSocket,
    shared: Weak<RefCell<Shared>>,
    mut chunks: mpsc::Sender<Vec<u8>>,
) -> Handlers {
    let open = Closure::<dyn FnMut(JsValue)>::new({
        let shared = shared.clone();
        move |_| {
            if let Some(shared) = shared.upgrade() {
                if let Some(reply) = shared.borrow_mut().opened.take() {
                    let _ = reply.send(Ok(()));
                }
            }
        }
    });
    let message = Closure::<dyn FnMut(MessageEvent)>::new({
        let shared = shared.clone();
        move |event: MessageEvent| {
            let Some(shared) = shared.upgrade() else {
                return;
            };
            // ArrayBuffer 以外（text）は wire の形式ではないため切断する。
            let Ok(chunk) = event.data().dyn_into::<js_sys::ArrayBuffer>() else {
                shared.borrow_mut().fail("Host応答の形式が不正です");
                return;
            };
            let bytes = js_sys::Uint8Array::new(&chunk).to_vec();
            if chunks.try_send(bytes).is_err() {
                shared.borrow_mut().fail("イベントが蓄積上限を超えました");
            }
        }
    });
    let close = Closure::<dyn FnMut(CloseEvent)>::new({
        let shared = shared.clone();
        move |_| {
            if let Some(shared) = shared.upgrade() {
                shared.borrow_mut().fail("WebSocketが切断されました");
            }
        }
    });
    let error = Closure::<dyn FnMut(JsValue)>::new(move |_| {
        if let Some(shared) = shared.upgrade() {
            shared.borrow_mut().fail("WebSocketが失敗しました");
        }
    });
    socket.set_onopen(Some(open.as_ref().unchecked_ref()));
    socket.set_onmessage(Some(message.as_ref().unchecked_ref()));
    socket.set_onclose(Some(close.as_ref().unchecked_ref()));
    socket.set_onerror(Some(error.as_ref().unchecked_ref()));
    Handlers {
        _open: open,
        _message: message,
        _close: close,
        _error: error,
    }
}

/// 受信ループ。フレーム単位で `ServerMessage` を取り出し、共通 Client へ渡す。
///
/// Host はメッセージへ kind を前置し、大きな frame を分割して送る。組み立ては
/// `WebSocketFrames` が担うため、分割の途中へ制御応答が挟まっても取り違えない。
pub(super) async fn receive_loop(
    mut chunks: mpsc::Receiver<Vec<u8>>,
    shared: Weak<RefCell<Shared>>,
) {
    let mut frames = WebSocketFrames::default();
    while let Some(chunk) = chunks.next().await {
        let Ok(complete) = frames.push(&chunk) else {
            fail(&shared, "Host応答の形式が不正です");
            return;
        };
        for frame in complete {
            if !deliver(&shared, &frame) {
                return;
            }
        }
    }
    if let Some(shared) = shared.upgrade() {
        shared.borrow_mut().fail("WebSocketが切断されました");
    }
}

/// 完成した frame を共通 Client へ渡す。`false` は接続を終えるべき失敗。
fn deliver(shared: &Weak<RefCell<Shared>>, frame: &[u8]) -> bool {
    let Some(shared) = shared.upgrade() else {
        return false;
    };
    let Ok(message) = serde_json::from_slice::<ServerMessage>(frame) else {
        shared.borrow_mut().fail("Host応答の形式が不正です");
        return false;
    };
    let result = handle_message(&mut shared.borrow_mut(), message);
    if let Err(error) = &result {
        shared.borrow_mut().fail(error);
    }
    result.is_ok()
}

/// 接続を終える失敗を記録する。
fn fail(shared: &Weak<RefCell<Shared>>, message: &str) {
    if let Some(shared) = shared.upgrade() {
        shared.borrow_mut().fail(message);
    }
}

pub(super) async fn wait<T>(
    reply: oneshot::Receiver<Result<T, String>>,
    timeout_ms: u32,
    error: &str,
) -> Result<T, String> {
    match select(reply, TimeoutFuture::new(timeout_ms)).await {
        Either::Left((Ok(result), _)) => result,
        _ => Err(error.to_owned()),
    }
}

fn handle_message(shared: &mut Shared, message: ServerMessage) -> Result<(), String> {
    if !shared.authenticated {
        if let ServerMessage::AuthRequired(required) = &message {
            if required.methods.is_empty() {
                return Err("認証方式が提示されませんでした".into());
            }
            let reply = shared
                .auth_required
                .take()
                .ok_or("認証方式の提示が重複しました")?;
            let _ = reply.send(Ok(()));
            return Ok(());
        }
        let hello = match &message {
            ServerMessage::Accepted(response) => &response.hello,
            ServerMessage::Error(error) => {
                return Err(authentication_error(error.code.as_str()));
            }
            _ => return Err("認証応答が不正です".into()),
        };
        if hello.protocol != CURRENT_PROTOCOL {
            return Err("protocolが一致しません".into());
        }
        shared
            .core
            .connected()
            .map_err(|_| "Clientを開始できません")?;
        shared.authenticated = true;
        shared.session_id = Some(hello.session_id.clone());
        let reply = shared
            .authentication
            .take()
            .ok_or("認証応答が重複しました")?;
        let _ = reply.send(Ok(message));
        return Ok(());
    }
    if let Some(event) = shared
        .core
        .receive(message)
        .map_err(|_| "Hostとの同期が途切れました")?
    {
        shared
            .events
            .try_send(event)
            .map_err(|_| "イベントが蓄積上限を超えました")?;
    }
    Ok(())
}
