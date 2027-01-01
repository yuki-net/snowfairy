use std::convert::Infallible;

use axum::{
    Router,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{
        Html, IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::get,
};
use futures_util::{Stream, stream};
use std::path::PathBuf;
use tokio::{
    net::TcpListener,
    sync::{broadcast, mpsc},
};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

use crate::{
    adapter::{
        addresses,
        builder::build,
        path::absolute,
        watcher::{rebuild_loop, watch},
    },
    model::{options::Options, watch_targets::WATCHED_DIRECTORIES},
    service::reload::{
        RELOAD_EVENT_NAME, RELOAD_EVENT_PATH, RELOAD_SCRIPT_PATH, inject_reload,
        reload_script_source,
    },
};

#[derive(Clone)]
struct AppState {
    dist: PathBuf,
    watch: bool,
    reload: broadcast::Sender<()>,
}

pub(crate) async fn run(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    let dist = absolute(&options.dist)?;
    let root = absolute(&options.root)?;
    if options.build || options.watch {
        build(&root).await?;
    }

    let (reload, _) = broadcast::channel(16);
    let state = AppState {
        dist: dist.clone(),
        watch: options.watch,
        reload: reload.clone(),
    };

    // 監視は配信の間ずっと生きている必要がある。
    let _watcher = if options.watch {
        let (changes, receiver) = mpsc::channel(64);
        let watcher = watch(&root, changes)?;
        tokio::spawn(rebuild_loop(root.clone(), receiver, reload));
        Some(watcher)
    } else {
        None
    };

    let app = Router::new()
        .route("/", get(index))
        // `/host/workspace` は SPA の状態を表すため、リロードでも index.html を返す。
        .route("/{host}/{workspace}", get(index))
        .route("/{host}/{workspace}/", get(index))
        .route(RELOAD_EVENT_PATH, get(reload_events))
        .route(RELOAD_SCRIPT_PATH, get(reload_script))
        .with_state(state)
        .fallback_service(ServeDir::new(&dist));
    let app = if options.watch {
        app.layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
    } else {
        app
    };
    let app = app.layer(SetResponseHeaderLayer::overriding(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    ));

    let listener = TcpListener::bind(options.listen).await?;
    let address = listener.local_addr()?;
    addresses::print(address);
    if options.watch {
        eprintln!("web: watching {}", WATCHED_DIRECTORIES.join(", "));
    }
    axum::serve(listener, app).await?;
    Ok(())
}

async fn index(State(state): State<AppState>) -> Response {
    match tokio::fs::read_to_string(state.dist.join("index.html")).await {
        Ok(html) => Html(inject_reload(&html, state.watch)).into_response(),
        Err(error) => (
            StatusCode::NOT_FOUND,
            format!("index.html を読めません: {error}"),
        )
            .into_response(),
    }
}

async fn reload_events(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let receiver = state.reload.subscribe();
    let events = stream::unfold(receiver, |mut receiver| async move {
        loop {
            match receiver.recv().await {
                Ok(()) => {
                    return Some((
                        Ok(Event::default()
                            .event(RELOAD_EVENT_NAME)
                            .data(RELOAD_EVENT_NAME)),
                        receiver,
                    ));
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

async fn reload_script() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        reload_script_source(),
    )
}
