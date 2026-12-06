//! Loopback-only, authenticated, read-only telemetry history.
use crate::storage::{self, HistoryPage};
use axum::{
    Json, Router,
    extract::Request,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use std::{io, sync::Arc};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

pub trait HistoryReader: Send + Sync + 'static {
    fn read(
        &self,
        device: &str,
        source: &str,
        limit: usize,
        cursor: Option<(&str, &str)>,
    ) -> io::Result<HistoryPage>;
}
struct PostgresReader;
impl HistoryReader for PostgresReader {
    fn read(
        &self,
        device: &str,
        source: &str,
        limit: usize,
        cursor: Option<(&str, &str)>,
    ) -> io::Result<HistoryPage> {
        storage::history_page(device, source, limit, cursor)
    }
}
#[derive(Clone)]
struct AppState {
    token: Arc<[u8]>,
    reader: Arc<dyn HistoryReader>,
    permits: Arc<Semaphore>,
}

pub fn router(token: String, reader: Arc<dyn HistoryReader>) -> Router {
    let state = AppState {
        token: token.into_bytes().into(),
        reader,
        permits: Arc::new(Semaphore::new(4)),
    };
    Router::new()
        .route("/health/live", get(|| async { StatusCode::OK }))
        .route("/health/ready", get(readiness))
        .route(
            "/api/v1/devices/{id}/telemetry",
            get(history).fallback(|| async { ApiError(StatusCode::METHOD_NOT_ALLOWED) }),
        )
        .layer(middleware::from_fn(no_store))
        .with_state(state)
}
async fn readiness(State(state): State<AppState>) -> StatusCode {
    let Ok(permit) = state.permits.clone().try_acquire_owned() else {
        return StatusCode::SERVICE_UNAVAILABLE;
    };
    match tokio::task::spawn_blocking(move || {
        let _permit = permit;
        storage::ready()
    })
    .await
    {
        Ok(Ok(())) => StatusCode::OK,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
}
async fn no_store(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
}
struct ApiError(StatusCode);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let code = match self.0 {
            StatusCode::UNAUTHORIZED => "unauthorized",
            StatusCode::BAD_REQUEST => "invalid_request",
            StatusCode::METHOD_NOT_ALLOWED => "method_not_allowed",
            StatusCode::SERVICE_UNAVAILABLE => "busy",
            _ => "internal_error",
        };
        let mut response = (self.0, Json(ErrorBody { error: code })).into_response();
        if self.0 == StatusCode::UNAUTHORIZED {
            response
                .headers_mut()
                .insert(header::WWW_AUTHENTICATE, "Bearer".parse().unwrap());
        }
        response
    }
}
#[derive(serde::Serialize)]
struct ErrorBody {
    error: &'static str,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Params {
    source: String,
    limit: Option<usize>,
    cursor_time: Option<String>,
    cursor_id: Option<String>,
}
#[derive(serde::Serialize)]
struct HistoryResponse {
    source: String,
    #[serde(flatten)]
    page: HistoryPage,
}
async fn history(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    query: Result<Query<Params>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<HistoryResponse>, ApiError> {
    let supplied = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    if !bool::from(supplied.as_bytes().ct_eq(&state.token)) {
        return Err(ApiError(StatusCode::UNAUTHORIZED));
    }
    let Query(p) = query.map_err(|_| ApiError(StatusCode::BAD_REQUEST))?;
    let limit = p.limit.unwrap_or(100);
    let valid_id = id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    let valid_cursor = match (&p.cursor_time, &p.cursor_id) {
        (None, None) => true,
        (Some(t), Some(i)) => storage::validate_cursor(t, i),
        _ => false,
    };
    if !valid_id
        || !matches!(p.source.as_str(), "simulator" | "tuya_local")
        || !(1..=1000).contains(&limit)
        || !valid_cursor
    {
        return Err(ApiError(StatusCode::BAD_REQUEST));
    }
    let permit = state
        .permits
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError(StatusCode::SERVICE_UNAVAILABLE))?;
    let reader = state.reader.clone();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let page = reader.read(
            &id,
            &p.source,
            limit,
            p.cursor_time.as_deref().zip(p.cursor_id.as_deref()),
        )?;
        Ok::<_, io::Error>(HistoryResponse {
            source: p.source,
            page,
        })
    })
    .await
    .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR))?;
    result
        .map(Json)
        .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR))
}

pub fn serve() -> io::Result<String> {
    let token = std::env::var("SMARTHOME_API_TOKEN")
        .ok()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| {
            io::Error::other("API token is required and must be 64 hexadecimal characters")
        })?;
    let port = std::env::var("SMARTHOME_API_PORT")
        .unwrap_or_else(|_| "3000".into())
        .parse::<u16>()
        .map_err(|_| io::Error::other("API port must be an integer from 0 to 65535"))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
        println!("listening on http://{}", listener.local_addr()?);
        axum::serve(listener, router(token, Arc::new(PostgresReader))).await
    })?;
    Ok(String::new())
}
