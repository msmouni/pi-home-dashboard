mod config;
mod ptz;
mod stream;

pub use ptz::Direction;

use axum::body::Bytes;
use config::CameraConfig;
use oxvif::OnvifSession;
use std::{fmt, sync::Arc};
use tokio::sync::{watch, Mutex, Notify};

/// IP camera: video is read over RTSP and movements are sent over ONVIF.
pub struct Camera {
    config: CameraConfig,
    frames: watch::Sender<Option<Bytes>>, // Latest JPEG, None when not streaming
    viewer_joined: Notify,
    onvif: Mutex<Option<OnvifSession>>, // Connected on first use, locked while moving
}

/// Written by hand to keep the camera password out of any debug output.
impl fmt::Debug for Camera {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Camera").finish_non_exhaustive()
    }
}

impl Camera {
    /// Get the latest frames. The camera is only streaming while there are receivers.
    pub fn subscribe(&self) -> watch::Receiver<Option<Bytes>> {
        let receiver = self.frames.subscribe();
        self.viewer_joined.notify_one();

        receiver
    }

    pub fn is_live(&self) -> bool {
        self.frames.borrow().is_some()
    }
}

/// Start handling the camera, or return None if it is not configured.
pub fn camera_setup() -> Option<Arc<Camera>> {
    let Some(config) = CameraConfig::load() else {
        println!("Camera not configured");
        return None;
    };

    let camera = Arc::new(Camera {
        config,
        frames: watch::Sender::new(None),
        viewer_joined: Notify::new(),
        onvif: Mutex::new(None),
    });

    tokio::spawn(stream::run(camera.clone()));

    Some(camera)
}
