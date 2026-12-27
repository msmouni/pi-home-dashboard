use crate::state::{session::verify_session, unix_time_ms, AppState};
use axum::{
    extract::{Path, State},
    Json,
};
use axum_extra::extract::CookieJar;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const PERMIT_JOIN_SECONDS: u8 = 60;

#[derive(Serialize, Default)]
pub struct PermitJoinStatus {
    active: bool,
    remaining_secs: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SwitchState {
    On,
    Off,
}

pub async fn zigbee_get_devices(State(state): State<AppState>, jar: CookieJar) -> Json<Vec<Value>> {
    if !verify_session(&state, jar) {
        return Json(Vec::new());
    }

    Json(state.hub.devices())
}

pub async fn zigbee_permit_join_status(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Json<PermitJoinStatus> {
    if !verify_session(&state, jar) {
        return Json(PermitJoinStatus::default());
    }

    let end = state.hub.permit_join_end().unwrap_or(0);
    let remaining_ms = (end - unix_time_ms()).max(0);

    Json(PermitJoinStatus {
        active: remaining_ms > 0,
        remaining_secs: (remaining_ms + 999) / 1000,
    })
}

/// Send a command to the hub, and return the text to show.
async fn send(state: AppState, jar: CookieJar, command: Value, success: &str) -> String {
    if !verify_session(&state, jar) {
        return "Unauthorized".into();
    }

    match state.hub.request(command).await {
        Ok(_) => success.into(),
        Err(err) => format!("Failed: {err}"),
    }
}

pub async fn zigbee_cancel_join(State(state): State<AppState>, jar: CookieJar) -> String {
    let command = json!({"cmd": "permit_join", "seconds": 0});

    send(state, jar, command, "Permit join cancelled").await
}

pub async fn zigbee_permit_join(State(state): State<AppState>, jar: CookieJar) -> String {
    let command = json!({"cmd": "permit_join", "seconds": PERMIT_JOIN_SECONDS});
    let success = format!("Permit join enabled for {PERMIT_JOIN_SECONDS} seconds");

    send(state, jar, command, &success).await
}

pub async fn zigbee_refresh(State(state): State<AppState>, jar: CookieJar) -> String {
    let command = json!({"cmd": "refresh"});

    send(state, jar, command, "Device refresh requested").await
}

pub async fn zigbee_switch(
    Path((id, switch)): Path<(String, SwitchState)>,
    State(state): State<AppState>,
    jar: CookieJar,
) -> String {
    let (on, success) = match switch {
        SwitchState::On => (true, "Turning on"),
        SwitchState::Off => (false, "Turning off"),
    };
    let command = json!({"cmd": "set", "device": id, "on": on});

    send(state, jar, command, success).await
}
