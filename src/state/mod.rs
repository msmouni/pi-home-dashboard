pub(crate) mod session;

use crate::{
    camera::Camera, hub::Hub, sensors::SensorData, utils::CircularBuffer, zigbee::PlugDevice,
};
use rumqttc::AsyncClient;
use session::UserSession;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const SENSORS_HISTORY_CAPACITY: usize = 500;

#[derive(Clone, Debug)]
pub(crate) struct AppState {
    sessions: Arc<Mutex<HashMap<String, UserSession>>>, // session_id → UserSession

    pub mqtt_client: Arc<Mutex<Option<AsyncClient>>>,
    pub zigbee_devices: Arc<Mutex<HashMap<String, PlugDevice>>>, // device_id → Device
    pub permit_join_end: Arc<Mutex<Option<i64>>>, // Unix time in ms, None when joining is disabled
    pub sensor_data: Arc<Mutex<CircularBuffer<SensorData, SENSORS_HISTORY_CAPACITY>>>, // TODO: handle multiple sensors
    pub hub: Arc<Hub>,
    pub camera: Option<Arc<Camera>>, // None when not configured
}

impl AppState {
    pub fn new(hub: Arc<Hub>, camera: Option<Arc<Camera>>) -> Self {
        Self {
            sessions: Arc::default(),
            mqtt_client: Arc::default(),
            zigbee_devices: Arc::default(),
            permit_join_end: Arc::default(),
            sensor_data: Arc::default(),
            hub,
            camera,
        }
    }
}

pub(crate) fn unix_time_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub fn state_try_login(
    state: &mut AppState,
    username: &String,
    password: &String,
) -> Option<String> {
    // TODO: replace with DB check
    if username == "admin" && password == "raspberry" {
        let session_id = Uuid::new_v4().to_string();

        state.sessions.lock().unwrap().insert(
            session_id.clone(),
            UserSession {
                username: username.clone(),
                session_start: SystemTime::now(),
            },
        );

        Some(session_id)
    } else {
        None
    }
}

pub fn state_logout(state: &mut AppState, session_id: &String) {
    state.sessions.lock().unwrap().remove(session_id);
}
