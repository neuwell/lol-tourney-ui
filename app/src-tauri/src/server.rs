//! Local HTTP server for the broadcast overlay (OBS browser source).
//!
//! - `GET /`, `GET /viewer.html` and other paths: the built viewer page and its assets
//! - `GET /draft`: the champion select scene (`draft.html`)
//!   (in dev builds, a redirect to the Vite dev server, which proxies `/ws` and `/api` back here)
//! - `GET /api/state`: the current [`ViewState`] as JSON
//! - `GET /ws`: WebSocket that sends the [`ViewState`] on connect and on every change

use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{
        ws::{Message, WebSocket},
        State, WebSocketUpgrade,
    },
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Redirect, Response},
    routing::get,
    Json, Router,
};
use tauri::{AppHandle, Url};
use tokio::net::TcpListener;

use crate::state::{Tracker, ViewState};

pub const DEFAULT_PORT: u16 = 3939;

#[derive(Clone)]
struct ServerState {
    app: AppHandle,
    tracker: Arc<Tracker>,
    /// Set in dev builds: the viewer is served by Vite instead of embedded assets.
    dev_url: Option<Url>,
}

pub struct Viewer {
    listener: TcpListener,
    pub url: String,
    pub draft_url: String,
}

/// Bind the viewer server. Port comes from `VIEWER_PORT` (default 3939), localhost only.
pub async fn bind(app: &AppHandle) -> std::io::Result<Viewer> {
    let port = std::env::var("VIEWER_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(DEFAULT_PORT);
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).await?;
    let (url, draft_url) = match dev_url(app) {
        // Vite serves the page in dev and proxies /ws back to this server.
        Some(dev) => (format!("{dev}viewer.html"), format!("{dev}draft.html")),
        None => (
            format!("http://localhost:{port}/"),
            format!("http://localhost:{port}/draft"),
        ),
    };
    Ok(Viewer {
        listener,
        url,
        draft_url,
    })
}

pub async fn serve(viewer: Viewer, app: AppHandle, tracker: Arc<Tracker>) {
    let state = ServerState {
        dev_url: dev_url(&app),
        app,
        tracker,
    };
    let router = Router::new()
        .route("/api/state", get(api_state))
        .route("/ws", get(ws_upgrade))
        .fallback(static_asset)
        .with_state(state);
    if let Err(e) = axum::serve(viewer.listener, router).await {
        log::error!("viewer server stopped: {e}");
    }
}

fn dev_url(app: &AppHandle) -> Option<Url> {
    if cfg!(debug_assertions) {
        app.config().build.dev_url.clone()
    } else {
        None
    }
}

async fn api_state(State(s): State<ServerState>) -> Json<ViewState> {
    Json(s.tracker.snapshot())
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(s): State<ServerState>) -> Response {
    ws.on_upgrade(move |socket| push_state(socket, s.tracker))
}

async fn push_state(mut socket: WebSocket, tracker: Arc<Tracker>) {
    let mut rx = tracker.subscribe();
    loop {
        let json = match serde_json::to_string(&*rx.borrow_and_update()) {
            Ok(json) => json,
            Err(e) => {
                log::error!("failed to serialize state: {e}");
                return;
            }
        };
        if socket.send(Message::text(json)).await.is_err() {
            return; // client went away
        }
        if rx.changed().await.is_err() {
            return; // app shutting down
        }
    }
}

async fn static_asset(State(s): State<ServerState>, uri: Uri) -> Response {
    let path = match uri.path() {
        "/" => "/viewer.html",
        "/draft" => "/draft.html",
        p => p,
    };
    if let Some(dev) = s.dev_url {
        let target = dev.join(path.trim_start_matches('/')).map(String::from);
        return match target {
            Ok(target) => Redirect::temporary(&target).into_response(),
            Err(_) => StatusCode::NOT_FOUND.into_response(),
        };
    }
    match s.app.asset_resolver().get(path.to_string()) {
        Some(asset) => ([(header::CONTENT_TYPE, asset.mime_type)], asset.bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
