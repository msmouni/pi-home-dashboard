use crate::{
    state::{session::verify_session, AppState},
    zigbee::{request_state, turn_off, turn_on, PlugDevice},
};
use axum::{
    extract::{Path, State},
    Json,
};
use axum_extra::extract::CookieJar;

pub async fn zigbee_get_devices(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Json<Vec<PlugDevice>> {
    if !verify_session(&state, jar) {
        return Json(Vec::new());
    }

    let mut devices = Vec::new();

    for device in state.zigbee_devices.lock().unwrap().values() {
        devices.push(device.clone());
    }

    Json(devices)
}

pub async fn zigbee_permit_join(State(state): State<AppState>, jar: CookieJar) -> &'static str {
    if !verify_session(&state, jar) {
        return "Unauthorized";
    }

    let opt_client = state.mqtt_client.lock().unwrap().clone();

    if let Some(client) = opt_client {
        let result = crate::zigbee::permit_join(&client).await;
        match result {
            Ok(_) => "Permit join enabled for 60 seconds",
            Err(_) => "Failed to enable permit join",
        }
    } else {
        "MQTT client not initialized"
    }
}

pub async fn zigbee_refresh(State(state): State<AppState>, jar: CookieJar) -> &'static str {
    if !verify_session(&state, jar) {
        return "Unauthorized";
    }

    let client = state.mqtt_client.lock().unwrap().clone();

    match client {
        Some(client) => {
            // The device list is pushed by Zigbee2MQTT whenever it changes, only states are requested
            let names: Vec<String> = state
                .zigbee_devices
                .lock()
                .unwrap()
                .keys()
                .cloned()
                .collect();

            for name in names {
                if request_state(&client, &name).await.is_err() {
                    return "Failed to refresh devices";
                }
            }

            "Device refresh requested"
        }
        None => "MQTT client not initialized",
    }
}

pub async fn zigbee_toggle(
    Path(id): Path<String>,
    State(state): State<AppState>,
    jar: CookieJar,
) -> &'static str {
    if !verify_session(&state, jar) {
        return "Unauthorized";
    }

    let device_info = {
        let devices = state.zigbee_devices.lock().unwrap();

        devices
            .get(&id)
            .map(|device| (device.name.clone(), device.state))
    };

    let opt_client = state.mqtt_client.lock().unwrap().clone();

    if let Some((device_name, device_state)) = device_info {
        if let Some(client) = opt_client {
            match device_state {
                Some(true) => {
                    turn_off(&client, &device_name).await;
                    "Turning off"
                }
                Some(false) => {
                    turn_on(&client, &device_name).await;
                    "Turning on"
                }
                None => match request_state(&client, &device_name).await {
                    Ok(_) => "Device state unknown, requesting it",
                    Err(_) => "Device state unknown",
                },
            }
        } else {
            "MQTT client not initialized"
        }
    } else {
        "Device not found"
    }
}
