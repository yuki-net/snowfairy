use super::{DeferredSharedActive, Editor};

/// `EditorEvent::Idle` を数えるための購読先。
struct Observer {
    _subscription: gpui::Subscription,
}
use crate::client_adapter::{ClientSnapshot, ClientWorker};
use gpui::prelude::*;
use sf_protocol::ids::DocumentId;

fn tab(id: &str) -> sf_app_core::client_state::DocumentTab {
    sf_app_core::client_state::DocumentTab {
        id: DocumentId::new(id),
        display_name: id.to_owned(),
        path: None,
        dirty: false,
        external_change: sf_protocol::document::ExternalChange::Unchanged,
        encoding: sf_protocol::document::Encoding::Utf8,
        active: false,
    }
}

fn tabs(ids: &[&str]) -> Vec<sf_app_core::client_state::DocumentTab> {
    ids.iter().map(|id| tab(id)).collect()
}

/// 入力完了時に届いた新しい snapshot が共有の active を追い越しても、
/// 保留した選択を反映して共有の active を失わない。
#[test]
fn a_deferred_shared_active_survives_a_newer_snapshot() {
    let tabs = tabs(&["a", "b"]);
    // 入力中は B を保留したまま、snapshot は受理しない。
    let mut shared = DeferredSharedActive::default();
    shared.defer(Some(DocumentId::new("b")));
    // 入力完了後に届いた新しい snapshot は A を選んでいる。
    let mut active = Some(DocumentId::new("a"));
    shared.apply_to(&mut active, &tabs);
    assert_eq!(active, Some(DocumentId::new("b")));
    // 反映した保留は消費し、次の snapshot では上書きしない。
    let mut next = Some(DocumentId::new("a"));
    shared.apply_to(&mut next, &tabs);
    assert_eq!(next, Some(DocumentId::new("a")));
}

/// 後からの明示的なタブ選択は共有の active より優先する。
#[test]
fn an_explicit_selection_wins_over_a_deferred_shared_active() {
    let tabs = tabs(&["a", "b", "c"]);
    let mut shared = DeferredSharedActive::default();
    shared.defer(Some(DocumentId::new("b")));
    // 入力の応答前にユーザーが C を選ぶ。
    shared.explicit_selection();
    let mut active = Some(DocumentId::new("c"));
    shared.apply_to(&mut active, &tabs);
    assert_eq!(active, Some(DocumentId::new("c")));
}

/// 共有側で閉じられた文書は選ばず、保留も捨てる。
#[test]
fn a_deferred_shared_active_ignores_a_closed_document() {
    let tabs = tabs(&["a"]);
    let mut shared = DeferredSharedActive::default();
    shared.defer(Some(DocumentId::new("b")));
    let mut active = Some(DocumentId::new("a"));
    shared.apply_to(&mut active, &tabs);
    assert_eq!(active, Some(DocumentId::new("a")));
    // 閉じられた文書の保留は残さない。
    let mut next = Some(DocumentId::new("a"));
    shared.apply_to(&mut next, &tabs);
    assert_eq!(next, Some(DocumentId::new("a")));
}

/// 保留が無ければ active を変えない。
#[test]
fn no_deferred_shared_active_keeps_the_snapshot_active() {
    let tabs = tabs(&["a", "b"]);
    let mut shared = DeferredSharedActive::default();
    let mut active = Some(DocumentId::new("a"));
    shared.apply_to(&mut active, &tabs);
    assert_eq!(active, Some(DocumentId::new("a")));
}

/// 本文を書き込んだ 3 つの文書を持つ Client と Editor を用意する。
fn fixture(cx: &mut gpui::TestAppContext) -> (gpui::Entity<Editor>, ClientSnapshot) {
    use sf_protocol::document::DocumentConnection;

    let port = crate::client_adapter::fixture::Fixture::default();
    let mut client = port.client();
    let opened = client.reconcile_snapshot();
    let ids = opened
        .tabs
        .iter()
        .map(|tab| tab.id.clone())
        .collect::<Vec<_>>();
    for (index, text) in ["fn first() {}", "fn second() {}", "fn third() {}"]
        .into_iter()
        .enumerate()
    {
        let revision = opened.documents[index].document.revision();
        port.edit(&ids[index], revision, 0..0, text)
            .expect("本文を書き込める");
    }
    let opened = client.reconcile_snapshot();
    let worker = ClientWorker::new(client);
    let editor = cx.update(|cx| cx.new(|cx| Editor::new_with_initial_snapshot(worker, false, cx)));
    // 直前の new_document で最後の文書が選ばれているため、先頭を表示しておく。
    let mut opened = opened;
    opened.active = opened.tabs.first().map(|tab| tab.id.clone());
    (editor, opened)
}

fn body(editor: &gpui::Entity<Editor>, cx: &mut gpui::TestAppContext) -> String {
    editor.read_with(cx, |editor, _| {
        let len = editor.document().len_chars();
        editor.document().slice_chars(0..len).unwrap_or_default()
    })
}

include!("pending_input_tests.rs");
