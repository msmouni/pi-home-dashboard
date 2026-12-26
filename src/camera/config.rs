use super::Quality;
use std::env;

const CAMERA_CONFIG_FILE: &str = "/etc/pi-home-dashboard/camera.env";

const SUBTYPE_PLACEHOLDER: &str = "{subtype}";

pub(super) struct CameraConfig {
    pub user: String,
    pub password: String,
    pub default_quality: Quality,
    rtsp_url: String, // contains SUBTYPE_PLACEHOLDER
    pub onvif_url: String,
    pub profile_token: String,
}

/// Get an environment variable, handling empty ones as missing.
fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

impl CameraConfig {
    /// Read the configuration from the environment, completed by a local `.env` file (development),
    /// then by CAMERA_CONFIG_FILE. Return None if the address or the password is missing.
    pub fn load() -> Option<Self> {
        for result in [
            dotenvy::dotenv().map(|_| ()),
            dotenvy::from_path(CAMERA_CONFIG_FILE),
        ] {
            match result {
                Err(err) if !err.not_found() => {
                    // The error itself may contain the line with the password
                    eprintln!("Failed to read a camera configuration file, check its syntax")
                }
                _ => {}
            }
        }

        let ip = var("CAMERA_IP")?;
        let password = var("CAMERA_PASSWORD")?;

        Some(Self {
            user: var("CAMERA_USER").unwrap_or_else(|| "admin".into()),
            password,
            default_quality: match var("CAMERA_RTSP_SUBTYPE").as_deref() {
                Some("1") => Quality::Sub,
                _ => Quality::Main,
            },
            rtsp_url: var("CAMERA_RTSP_URL").unwrap_or_else(|| {
                format!("rtsp://{ip}:554/cam/realmonitor?channel=1&subtype={SUBTYPE_PLACEHOLDER}")
            }),
            onvif_url: var("ONVIF_DEVICE_URL")
                .unwrap_or_else(|| format!("http://{ip}/onvif/device_service")),
            profile_token: var("CAMERA_PROFILE_TOKEN").unwrap_or_else(|| "Profile000".into()),
        })
    }

    pub fn rtsp_url(&self, quality: Quality) -> String {
        let subtype = match quality {
            Quality::Main => "0",
            Quality::Sub => "1",
        };

        self.rtsp_url.replace(SUBTYPE_PLACEHOLDER, subtype)
    }
}
