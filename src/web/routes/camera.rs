use crate::{
    camera::Direction,
    state::{session::verify_session, AppState},
};
use axum::{
    body::{Body, Bytes},
    extract::{Path, State},
    http::header::{CACHE_CONTROL, CONTENT_TYPE},
    response::{IntoResponse, Response},
    Json,
};
use axum_extra::extract::CookieJar;
use serde::Serialize;
use std::{convert::Infallible, time::Duration};
use tokio::time::timeout;

const SESSION_CHECK_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraStatus {
    Unauthorized,
    NotConfigured,
    Connecting,
    Live,
}

pub async fn camera_status(State(state): State<AppState>, jar: CookieJar) -> Json<CameraStatus> {
    if !verify_session(&state, jar) {
        return Json(CameraStatus::Unauthorized);
    }

    Json(match &state.camera {
        None => CameraStatus::NotConfigured,
        Some(camera) if camera.is_live() => CameraStatus::Live,
        Some(_) => CameraStatus::Connecting,
    })
}

/// MJPEG stream: each frame replaces the previous one in an <img>
pub async fn camera_stream(State(state): State<AppState>, jar: CookieJar) -> Response {
    if !verify_session(&state, jar.clone()) {
        return "Unauthorized".into_response();
    }

    let Some(camera) = state.camera.clone() else {
        return "Camera not configured".into_response();
    };

    let mut frames = camera.subscribe();

    let stream = async_stream::stream! {
        loop {
            let changed = timeout(SESSION_CHECK_INTERVAL, frames.changed()).await;

            // The response never ends by itself, so it has to be closed with the session
            if !verify_session(&state, jar.clone()) {
                break;
            }

            match changed {
                Ok(Ok(_)) => {}
                Ok(Err(_)) => break,
                Err(_) => continue, // no new frame yet
            }

            let frame = frames.borrow_and_update().clone();

            if let Some(frame) = frame {
                yield Ok::<_, Infallible>(Bytes::from(format!(
                    "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                    frame.len()
                )));
                yield Ok(frame);
                yield Ok(Bytes::from_static(b"\r\n"));
            }
        }
    };

    (
        [
            (CONTENT_TYPE, "multipart/x-mixed-replace; boundary=frame"),
            (CACHE_CONTROL, "no-store"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

pub async fn camera_move(
    Path(direction): Path<Direction>,
    State(state): State<AppState>,
    jar: CookieJar,
) -> &'static str {
    if !verify_session(&state, jar) {
        return "Unauthorized";
    }

    match state.camera.clone() {
        Some(camera) => tokio::spawn(async move { camera.step(direction).await })
            .await
            .unwrap_or("Failed to move the camera"),
        None => "Camera not configured",
    }
}
