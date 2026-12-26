use super::Camera;
use oxvif::{OnvifError, OnvifSession};
use serde::Deserialize;
use std::time::Duration;
use tokio::time::sleep;

const MOVE_SPEED: f32 = 0.35;
const MOVE_DURATION: Duration = Duration::from_millis(350);
const STOP_ATTEMPTS: usize = 3;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    fn pan_tilt(self) -> (f32, f32) {
        match self {
            Direction::Up => (0.0, MOVE_SPEED),
            Direction::Down => (0.0, -MOVE_SPEED),
            Direction::Left => (-MOVE_SPEED, 0.0),
            Direction::Right => (MOVE_SPEED, 0.0),
        }
    }
}

impl Camera {
    /// Move the camera a little. This must run to completion, as the camera moves until it is told
    /// to stop: spawn it instead of awaiting it from a handler, which is dropped if the client leaves.
    pub async fn step(&self, direction: Direction) -> &'static str {
        let Ok(mut onvif) = self.onvif.try_lock() else {
            return "Camera is already moving";
        };

        // The session is only put back on success, to reconnect after an error
        let session = match onvif.take() {
            Some(session) => session,
            None => match self.connect().await {
                Ok(session) => session,
                Err(err) => {
                    eprintln!("Camera ONVIF connection error: {err}");
                    return "Failed to connect to the camera";
                }
            },
        };

        match self.move_and_stop(&session, direction).await {
            Ok(_) => {
                *onvif = Some(session);
                "Camera moved"
            }
            Err(err) => {
                eprintln!("Camera move error: {err}");
                "Failed to move the camera"
            }
        }
    }

    async fn connect(&self) -> Result<OnvifSession, OnvifError> {
        OnvifSession::builder(&self.config.onvif_url)
            .with_credentials(&self.config.user, &self.config.password)
            .with_clock_sync()
            .build()
            .await
    }

    async fn move_and_stop(
        &self,
        session: &OnvifSession,
        direction: Direction,
    ) -> Result<(), OnvifError> {
        let profile = &self.config.profile_token;
        let (pan, tilt) = direction.pan_tilt();

        let moved = session.ptz_continuous_move(profile, pan, tilt, 0.0).await;

        if moved.is_ok() {
            sleep(MOVE_DURATION).await;
        }

        // Stop even after an error: the camera may have received the command anyway
        let mut stopped = session.ptz_stop(profile).await;
        for _ in 1..STOP_ATTEMPTS {
            if stopped.is_ok() {
                break;
            }
            stopped = session.ptz_stop(profile).await;
        }

        moved.and(stopped)
    }
}
