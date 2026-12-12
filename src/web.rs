//! HTTP API, server-sent event stream and the embedded web UI.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{Stream, StreamExt};
use serde::Deserialize;
use tokio_stream::wrappers::WatchStream;

use crate::state::AppState;

type Shared = Arc<AppState>;

/// UI files compiled into the binary: (path, content type, body).
static ASSETS: &[(&str, &str, &[u8])] = &[
    ("style.css", "text/css; charset=utf-8", include_bytes!("../web/style.css")),
    ("js/app.js", "text/javascript; charset=utf-8", include_bytes!("../web/js/app.js")),
    ("js/i18n.js", "text/javascript; charset=utf-8", include_bytes!("../web/js/i18n.js")),
    ("js/fmt.js", "text/javascript; charset=utf-8", include_bytes!("../web/js/fmt.js")),
    ("js/charts.js", "text/javascript; charset=utf-8", include_bytes!("../web/js/charts.js")),
    ("js/skymap.js", "text/javascript; charset=utf-8", include_bytes!("../web/js/skymap.js")),
    ("js/panels.js", "text/javascript; charset=utf-8", include_bytes!("../web/js/panels.js")),
    ("vendor/echarts.min.js", "text/javascript; charset=utf-8", include_bytes!("../web/vendor/echarts.min.js")),
    ("favicon.svg", "image/svg+xml", include_bytes!("../web/favicon.svg")),
];

const INDEX: &str = include_str!("../web/index.html");

pub fn router(state: Shared) -> Router {
    Router::new()
        .route("/", get(|| async { ([(header::CACHE_CONTROL, "no-cache")], axum::response::Html(INDEX)) }))
        .route("/assets/{*path}", get(asset))
        .route("/api/snapshot", get(snapshot))
        .route("/api/stream", get(stream))
        .route("/api/history", get(history))
        .route("/api/obstruction-map", get(obstruction_map))
        .route("/api/metrics", get(metrics))
        .route("/api/speedtest", get(speed_results).post(speed_start))
        .route("/api/speedtest/schedule", post(speed_schedule))
        .with_state(state)
}

fn json_text(body: String) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

fn unavailable(what: &str) -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({ "error": format!("{what} not available yet") })))
        .into_response()
}

async fn asset(Path(path): Path<String>) -> Response {
    let Some((_, mime, body)) = ASSETS.iter().find(|(p, _, _)| *p == path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let cache = if path.starts_with("vendor/") { "public, max-age=604800, immutable" } else { "no-cache" };
    ([(header::CONTENT_TYPE, *mime), (header::CACHE_CONTROL, cache)], *body).into_response()
}

async fn snapshot(State(s): State<Shared>) -> Response {
    json_text(s.snapshot_json())
}

async fn stream(State(s): State<Shared>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let events = WatchStream::new(s.subscribe()).map(|json| Ok(Event::default().event("tick").data(&*json)));
    Sse::new(events).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

async fn history(State(s): State<Shared>) -> Response {
    let h = s.dish.read().unwrap().history.clone();
    match h {
        Some(h) => json_text(serde_json::to_string(&*h).expect("serializable")),
        None => unavailable("dish history"),
    }
}

async fn obstruction_map(State(s): State<Shared>) -> Response {
    let m = s.dish.read().unwrap().map.clone();
    match m {
        Some(m) => json_text(serde_json::to_string(&*m).expect("serializable")),
        None => unavailable("obstruction map"),
    }
}

#[derive(Deserialize)]
struct MetricsQuery {
    hours: Option<u32>,
}

async fn metrics(State(s): State<Shared>, Query(q): Query<MetricsQuery>) -> Response {
    let hours = i64::from(q.hours.unwrap_or(24).clamp(1, 168));
    let since = crate::state::now_ms() / 1000 - hours * 3600;
    let points = s.metrics.lock().unwrap().since(since);
    Json(points).into_response()
}

async fn speed_results(State(s): State<Shared>) -> Response {
    Json(s.speed.results()).into_response()
}

async fn speed_start(State(s): State<Shared>) -> Response {
    if s.speed.start() {
        StatusCode::ACCEPTED.into_response()
    } else {
        (StatusCode::CONFLICT, Json(serde_json::json!({ "error": "a speed test is already running" })))
            .into_response()
    }
}

#[derive(Deserialize)]
struct Schedule {
    every_min: u32,
}

async fn speed_schedule(State(s): State<Shared>, Json(body): Json<Schedule>) -> Response {
    if body.every_min > 24 * 60 {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "every_min must be 0..=1440" })))
            .into_response();
    }
    s.speed.set_every(body.every_min);
    s.publish();
    StatusCode::NO_CONTENT.into_response()
}
