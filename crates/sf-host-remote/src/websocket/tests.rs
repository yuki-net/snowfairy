use super::*;
use std::{sync::Arc, sync::Mutex};

/// 書かれたメッセージを記録する sink と、その記録先。
type RecordingSink = std::pin::Pin<Box<dyn Sink<Message, Error = tungstenite::Error> + Send>>;

/// 書かれたメッセージを順に記録する sink。
///
/// 実際の TCP と同じく書き込みのたびに他 task へ譲る。譲らずに書けると、
/// 送信 task が 1 回の poll で frame を書き切ってしまい、優先度の検証にならない。
fn recording_sink() -> (RecordingSink, Arc<Mutex<Vec<Message>>>) {
    let written = Arc::new(Mutex::new(Vec::new()));
    let sink = futures_util::sink::unfold(written.clone(), |written, message| async move {
        tokio::task::yield_now().await;
        written.lock().unwrap().push(message);
        Ok::<_, tungstenite::Error>(written)
    });
    let sink: RecordingSink = Box::pin(sink);
    (sink, written)
}

fn kinds(written: &[Message]) -> Vec<u8> {
    written
        .iter()
        .filter_map(|message| match message {
            Message::Binary(bytes) => bytes.first().copied(),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn control_preempts_a_split_frame_before_its_last_chunk() {
    const CHUNKS: usize = 64;
    let (sink, written) = recording_sink();
    let writer = spawn_writer(sink);
    let frame = Bytes::from(vec![7_u8; WRITE_CHUNK_BYTES * CHUNKS]);
    writer.try_send_bulk(frame.clone()).unwrap();
    // 最初の断片が書かれてから制御を積む。
    while written.lock().unwrap().is_empty() {
        tokio::task::yield_now().await;
    }
    writer
        .send(ControlFrame::Frame(Bytes::from_static(b"reply")))
        .await
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while written.lock().unwrap().len() < CHUNKS + 1 && tokio::time::Instant::now() < deadline {
        tokio::task::yield_now().await;
    }
    let written = written.lock().unwrap();
    let kinds = kinds(&written);
    assert_eq!(kinds.len(), CHUNKS + 1);
    // 制御応答は frame の最後の断片より前に書かれる。
    let reply = kinds
        .iter()
        .position(|kind| *kind == WEB_SOCKET_KIND_WHOLE)
        .expect("reply must be written");
    assert!(reply > 0 && reply < kinds.len() - 1);
    // 制御応答は分割中の断片に混ざらず、独立したメッセージとして書かれる。
    let Message::Binary(bytes) = &written[reply] else {
        panic!("reply must be binary")
    };
    assert_eq!(&bytes[1..], b"reply");
    // 断片を繋ぐと元の frame に戻る。
    let mut assembled = Vec::new();
    for message in written.iter() {
        let Message::Binary(bytes) = message else {
            panic!("frames must be binary")
        };
        if bytes[0] == WEB_SOCKET_KIND_CONTINUATION {
            assembled.extend_from_slice(&bytes[1..]);
        }
    }
    assert_eq!(assembled, frame);
}

#[tokio::test]
async fn a_frame_that_fits_one_message_is_not_split() {
    let (sink, written) = recording_sink();
    let writer = spawn_writer(sink);
    writer.try_send_bulk(Bytes::from_static(b"small")).unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while written.lock().unwrap().is_empty() && tokio::time::Instant::now() < deadline {
        tokio::task::yield_now().await;
    }
    let written = written.lock().unwrap();
    assert_eq!(kinds(&written), vec![WEB_SOCKET_KIND_WHOLE]);
}

#[test]
fn a_frame_is_split_at_the_write_chunk_boundary() {
    let frame = Bytes::from(vec![7_u8; WRITE_CHUNK_BYTES * 2 + 10]);
    let mut chunked = ChunkedFrame::new(frame.clone());
    let mut seen = Vec::new();
    while let Some((kind, chunk)) = chunked.next() {
        assert_eq!(kind, WEB_SOCKET_KIND_CONTINUATION);
        assert!(!chunk.is_empty());
        assert!(chunk.len() <= WRITE_CHUNK_BYTES);
        seen.extend_from_slice(&chunk);
    }
    assert_eq!(seen, frame);
    assert!(chunked.next().is_none());
}

#[test]
fn a_small_frame_is_written_whole() {
    let frame = Bytes::from_static(b"small");
    let mut chunked = ChunkedFrame::new(frame.clone());
    assert_eq!(chunked.next(), Some((WEB_SOCKET_KIND_WHOLE, frame)));
    assert!(chunked.next().is_none());
}
