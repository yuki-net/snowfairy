//! WebSocket 接続の要求・イベント処理と、ローカル複製への反映。

use std::{cell::RefCell, collections::HashSet, path::Path, rc::Rc};

use futures_channel::mpsc;
use sf_client::AsyncHostConnection;
use sf_client::browser::BrowserConnection;
use sf_protocol::document::ExternalChange;
use sf_protocol::wire::{
    DocumentOpenRequest, FileTreeEntry, FileTreeRequest, RequestBody, ResponseBody,
    WorkspaceId as ApiWorkspaceId, WorkspaceRelativePath,
};
use sf_protocol::workspace::{FileEntry, merge_root_children, merge_tree_children};

use self::events::notify_documents;
use super::{MAX_PRELOAD_BYTES, ROOT, api_workspace};
use crate::state::web_replica::{
    DocumentState, PreloadPlan, Replica, document_from_snapshot, local_id, owner_of, preload_plan,
};
use crate::state::web_tree::{TreeLister, collect_children};

mod command;
mod events;
mod workbench;

pub(super) use events::{event_pump, pump};

pub(super) async fn request(
    connection: &BrowserConnection,
    body: RequestBody,
) -> Result<ResponseBody, String> {
    match AsyncHostConnection::request(connection, body).await? {
        ResponseBody::Error(error) => Err(error.code.as_str().to_owned()),
        body => Ok(body),
    }
}

/// 拡張 dispatch のエラーは Host が公開用の固定文言を detail に載せる。
/// Git の権限不足などを UI でそのまま示せるよう、dispatch だけ detail を優先する。
pub(super) async fn request_dispatch(
    connection: &BrowserConnection,
    body: RequestBody,
) -> Result<ResponseBody, String> {
    match AsyncHostConnection::request(connection, body).await? {
        ResponseBody::Error(error) => Err(error
            .detail
            .unwrap_or_else(|| error.code.as_str().to_owned())),
        body => Ok(body),
    }
}

/// 実接続から directory 一覧を取り出す `TreeLister`。
struct HostTree<'a> {
    connection: &'a BrowserConnection,
    workspace: &'a ApiWorkspaceId,
}

impl TreeLister for HostTree<'_> {
    async fn list(
        &self,
        directory: Option<WorkspaceRelativePath>,
    ) -> Result<Vec<FileTreeEntry>, String> {
        let body = request(
            self.connection,
            RequestBody::FileTree(FileTreeRequest {
                workspace_id: self.workspace.clone(),
                path: directory,
            }),
        )
        .await?;
        match body {
            ResponseBody::FileTree(response) => Ok(response.entries),
            _ => Err("FileTree応答が不正です".into()),
        }
    }
}

/// Host のファイルツリーの root 直下だけを取得する。子孫は展開時に取得する。
/// path は Web の仮想 root 配下になる。
pub(super) async fn fetch_tree(
    connection: &BrowserConnection,
    workspace: &ApiWorkspaceId,
) -> Result<Vec<FileEntry>, String> {
    collect_children(
        &HostTree {
            connection,
            workspace,
        },
        None,
    )
    .await
}

/// 展開された directory の直下を Host から取得し、replica.entries へマージする。
/// 応答待ちの間に Workspace が変わっていた場合は、古い一覧を適用せずに捨てる。
pub(super) async fn load_children(
    connection: &BrowserConnection,
    replica: &Rc<RefCell<Replica>>,
    document_changes: &RefCell<Vec<mpsc::UnboundedSender<()>>>,
    directory: WorkspaceRelativePath,
) -> Result<(), String> {
    let workspace = replica.borrow().workspace.clone();
    let api = api_workspace(&workspace);
    let result = collect_children(
        &HostTree {
            connection,
            workspace: &api,
        },
        Some(directory.clone()),
    )
    .await;
    if replica.borrow().workspace != workspace {
        return Ok(());
    }
    let children = match result {
        Ok(children) => children,
        Err(error) => {
            // 失敗した directory は未要求に戻し、次の展開で取り直せるようにする。
            replica
                .borrow_mut()
                .loaded_directories
                .remove(Path::new(directory.as_str()));
            return Err(error);
        }
    };
    merge_tree_children(
        &mut replica.borrow_mut().entries,
        Path::new(directory.as_str()),
        children,
    );
    // replica.entries が変わったことを UI へ知らせ、snapshot を取り直させる。
    notify_documents(document_changes);
    Ok(())
}

/// FilesChanged を受け、読み込み済みの directory だけを取り直す。
/// root を先に置き換え（生き残ったノードの子孫は保持）、以降は読み込み済みの
/// directory を浅い順に取り直す。取得に失敗した directory は旧い子孫を残す。
/// 応答待ちの間に Workspace が変わっていた場合は、古い一覧を適用せずに捨てる。
pub(super) async fn reload_loaded_tree(
    connection: &BrowserConnection,
    replica: &Rc<RefCell<Replica>>,
    document_changes: &RefCell<Vec<mpsc::UnboundedSender<()>>>,
) {
    let workspace = replica.borrow().workspace.clone();
    let api = api_workspace(&workspace);
    let loaded = replica.borrow().loaded_directories.clone();
    let tree = HostTree {
        connection,
        workspace: &api,
    };
    // root を取り直す。失敗したら警告して何も適用せずに終える。
    let root_children = match collect_children(&tree, None).await {
        Ok(children) => children,
        Err(error) => {
            web_sys::console::warn_1(
                &format!("Host同期: root の再取得に失敗しました: {error}").into(),
            );
            return;
        }
    };
    if replica.borrow().workspace != workspace {
        return;
    }
    merge_root_children(&mut replica.borrow_mut().entries, root_children);
    // 読み込み済みの directory を浅い順に取り直す。親のマージが子のマージを
    // 上書きしないよう、depth の昇順で適用する。
    let mut directories = loaded.into_iter().collect::<Vec<_>>();
    directories.sort_by_key(|path| path.components().count());
    let mut refreshed = HashSet::new();
    for directory in directories {
        let Ok(relative) = WorkspaceRelativePath::from_path(&directory) else {
            continue;
        };
        let result = collect_children(&tree, Some(relative)).await;
        if replica.borrow().workspace != workspace {
            return;
        }
        match result {
            Ok(children) => {
                let mut replica = replica.borrow_mut();
                // root の置き換えで消えた directory はマージも loaded も更新しない。
                if replica
                    .entries
                    .iter()
                    .any(|entry| entry.relative_path == directory)
                {
                    merge_tree_children(&mut replica.entries, &directory, children);
                    refreshed.insert(directory);
                }
            }
            Err(error) => {
                web_sys::console::warn_1(
                    &format!(
                        "Host同期: {} の再取得に失敗しました: {error}",
                        directory.display()
                    )
                    .into(),
                );
            }
        }
    }
    replica.borrow_mut().loaded_directories = refreshed;
    notify_documents(document_changes);
}

/// 初回表示に必要な最小限の文書だけを先読みする。
///
/// 対象は `preload_plan` が選ぶ 1 件だけ。共有タブ構成がある場合は active 文書を
/// 本文の上限なしで読み（初回描画の表示対象のため）、共有状態が無い場合だけ
/// README.md 等の initial 文書を `MAX_PRELOAD_BYTES` の対象として読む。
/// active 文書の取得失敗は接続を失敗させず、復元時の `Command::Open` に任せる。
pub(super) async fn preload(
    connection: &BrowserConnection,
    replica: &Rc<RefCell<Replica>>,
    workspace: &ApiWorkspaceId,
) -> Result<(), String> {
    let Some(plan) = preload_plan(&replica.borrow()) else {
        return Ok(());
    };
    let (path, relative, byte_capped, set_initial) = match plan {
        PreloadPlan::Active(path, relative) => (path, relative, false, false),
        PreloadPlan::Initial(path, relative) => (path, relative, true, true),
    };
    let body = request(
        connection,
        RequestBody::DocumentOpen(DocumentOpenRequest {
            workspace_id: workspace.clone(),
            path: relative,
        }),
    )
    .await;
    let body = match body {
        Ok(body) => body,
        Err(error) => {
            if byte_capped {
                return Err(error);
            }
            web_sys::console::warn_1(&format!("初回表示の文書を先読みできません: {error}").into());
            return Ok(());
        }
    };
    let ResponseBody::DocumentOpen(response) = body else {
        if byte_capped {
            return Err("DocumentOpen応答が不正です".into());
        }
        web_sys::console::warn_1(&"初回表示の文書の応答が不正です".into());
        return Ok(());
    };
    let snapshot = response.document;
    if byte_capped && snapshot.content.len() > MAX_PRELOAD_BYTES {
        return Ok(());
    }
    let mut replica = replica.borrow_mut();
    let local = local_id(&mut replica);
    let document = document_from_snapshot(&snapshot, Some(path.clone()));
    let state = DocumentState {
        host: Some(snapshot.document_id.clone()),
        path: Some(path.clone()),
        document,
        acked: snapshot.content.clone(),
        host_revision: snapshot.revision,
        loaded: true,
        external_change: ExternalChange::Unchanged,
        owner: owner_of(&snapshot),
    };
    replica.by_path.insert(path.clone(), local.clone());
    replica.documents.insert(local, state);
    if set_initial {
        replica.initial = Some(path);
    }
    Ok(())
}
