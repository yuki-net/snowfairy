use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use notify::Watcher;
use tokio::{
    sync::{broadcast, mpsc},
    time::timeout,
};

use super::builder::build;
use crate::{
    model::watch_targets::{WATCHED_DIRECTORIES, WATCHED_FILES},
    service::reload::is_relevant,
};

const DEBOUNCE: Duration = Duration::from_millis(250);

pub(crate) fn watch(
    root: &Path,
    changes: mpsc::Sender<()>,
) -> notify::Result<notify::RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        if let Ok(event) = result
            && (event.kind.is_modify() || event.kind.is_create() || event.kind.is_remove())
            && event.paths.iter().any(|path| is_relevant(path))
        {
            let _ = changes.try_send(());
        }
    })?;
    for directory in WATCHED_DIRECTORIES {
        let path = root.join(directory);
        if path.is_dir() {
            watcher.watch(&path, notify::RecursiveMode::Recursive)?;
        }
    }
    for file in WATCHED_FILES {
        let path = root.join(file);
        if path.is_file() {
            watcher.watch(&path, notify::RecursiveMode::NonRecursive)?;
        }
    }
    Ok(watcher)
}

pub(crate) async fn rebuild_loop(
    root: PathBuf,
    mut changes: mpsc::Receiver<()>,
    reload: broadcast::Sender<()>,
) {
    while changes.recv().await.is_some() {
        // 連続保存を1回のビルドにまとめる。
        loop {
            match timeout(DEBOUNCE, changes.recv()).await {
                Ok(Some(_)) => continue,
                Ok(None) => return,
                Err(_) => break,
            }
        }
        match build(&root).await {
            Ok(()) => {
                eprintln!("web: rebuilt");
                let _ = reload.send(());
            }
            // 失敗したら古い Wasm を配り続け、次の保存で再試行する。
            Err(error) => eprintln!("web: build failed: {error}"),
        }
    }
}
