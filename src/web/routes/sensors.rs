use crate::state::{session::verify_session, unix_time_ms, AppState};
use axum::{extract::State, Json};
use axum_extra::extract::CookieJar;
use serde_json::Value;

const HISTORY_MS: i64 = 24 * 3600 * 1000;

pub async fn get_sensors(State(state): State<AppState>, jar: CookieJar) -> Json<Vec<Value>> {
    if !verify_session(&state, jar) {
        return Json(Vec::new());
    }

    let since = unix_time_ms() - HISTORY_MS;
    Json(state.hub.sensors_with_history(since).await)
}
