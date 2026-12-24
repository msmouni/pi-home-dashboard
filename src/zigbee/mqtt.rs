use chrono::Local;
use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use serde_json::Value;
use std::time::Duration;

use crate::{sensors::SensorData, state::AppState, zigbee::PlugDevice};

const MQTT_BROKER: &str = "localhost";
const MQTT_PORT: u16 = 1883;

pub async fn permit_join(client: &AsyncClient) -> Result<(), rumqttc::ClientError> {
    client
        .publish(
            "zigbee2mqtt/bridge/request/permit_join",
            QoS::AtMostOnce,
            false,
            r#"{"time":60}"#,
        )
        .await
}

pub async fn cancel_join(client: &AsyncClient) -> Result<(), rumqttc::ClientError> {
    client
        .publish(
            "zigbee2mqtt/bridge/request/permit_join",
            QoS::AtMostOnce,
            false,
            r#"{"time":0}"#,
        )
        .await
}

pub async fn turn_on(client: &AsyncClient, device: &str) {
    client
        .publish(
            format!("zigbee2mqtt/{}/set", device),
            QoS::AtMostOnce,
            false,
            r#"{"state":"ON"}"#,
        )
        .await
        .unwrap();
}

pub async fn turn_off(client: &AsyncClient, device: &str) {
    client
        .publish(
            format!("zigbee2mqtt/{}/set", device),
            QoS::AtMostOnce,
            false,
            r#"{"state":"OFF"}"#,
        )
        .await
        .unwrap();
}

/// Ask a device to report its state, Zigbee2MQTT answers on `zigbee2mqtt/<device>`
pub async fn request_state(client: &AsyncClient, device: &str) -> Result<(), rumqttc::ClientError> {
    client
        .publish(
            format!("zigbee2mqtt/{}/get", device),
            QoS::AtMostOnce,
            false,
            r#"{"state":""}"#,
        )
        .await
}

/// (Re)subscribe to all topics.
///
/// The broker forgets subscriptions when the connection drops (clean session), so this has to be
/// done on every connection and not only at startup.
async fn subscribe_all(client: &AsyncClient) -> Result<(), rumqttc::ClientError> {
    /* zigbee2mqtt devices: the retained device list is sent back on subscription */
    client.subscribe("zigbee2mqtt/#", QoS::AtMostOnce).await?;

    /* WIFI/mqtt sensors */
    client.subscribe("sensors/#", QoS::AtMostOnce).await
}

fn handle_bridge_info(app_state: &AppState, payload: &str) {
    let Ok(json) = serde_json::from_str::<Value>(payload) else {
        return;
    };

    let permit_join = json.get("permit_join").and_then(|v| v.as_bool());
    let permit_join_end = json.get("permit_join_end").and_then(|v| v.as_i64());

    *app_state.permit_join_end.lock().unwrap() =
        permit_join_end.filter(|_| permit_join == Some(true));
}

fn handle_bridge_devices(app_state: &AppState, payload: &str) {
    let Ok(json) = serde_json::from_str::<Value>(payload) else {
        return;
    };

    let Some(array) = json.as_array() else {
        return;
    };

    let mut devices = app_state.zigbee_devices.lock().unwrap();
    let mut names = Vec::new();

    for item in array {
        if let Some(dev_type) = item.get("type").and_then(|v| v.as_str()) {
            /* Ignore Coordinator devices */
            if dev_type == "Coordinator" {
                continue;
            }
        }

        let Some(friendly_name) = item.get("friendly_name").and_then(|v| v.as_str()) else {
            continue;
        };

        names.push(friendly_name.to_string());

        devices
            .entry(friendly_name.to_string())
            .or_insert(PlugDevice {
                id: friendly_name.to_string(),
                name: friendly_name.to_string(),

                state: None,
                power: None,
                voltage: None,
                current: None,
            });
    }

    drop(devices);

    // Device states are not retained by the broker, so they have to be requested
    let client = app_state.mqtt_client.lock().unwrap().clone();

    if let Some(client) = client {
        // Not awaited here: the event loop calling this function is what drains the client's queue
        tokio::spawn(async move {
            for name in names {
                if let Err(e) = request_state(&client, &name).await {
                    println!("Failed to request state of {}: {:?}", name, e);
                }
            }
        });
    }
}

fn handle_device_update(app_state: &AppState, device_id: &str, payload: &str) {
    let Ok(json) = serde_json::from_str::<Value>(payload) else {
        return;
    };

    let mut devices = app_state.zigbee_devices.lock().unwrap();

    let device = devices.entry(device_id.to_string()).or_insert(PlugDevice {
        id: device_id.to_string(),
        name: device_id.to_string(),

        state: None,
        power: None,
        voltage: None,
        current: None,
    });

    if let Some(v) = json.get("power").and_then(|v| v.as_f64()) {
        device.power = Some(v as f32);
    }

    if let Some(v) = json.get("voltage").and_then(|v| v.as_f64()) {
        device.voltage = Some(v as f32);
    }

    if let Some(v) = json.get("current").and_then(|v| v.as_f64()) {
        device.current = Some(v as f32);
    }

    if let Some(v) = json.get("state").and_then(|v| v.as_str()) {
        device.state = Some(v == "ON");
    }
}

fn handle_zigbee_devices(app_state: &AppState, topic: &str, payload: &str) {
    // Device discovery topic - update device list
    if topic == "zigbee2mqtt/bridge/devices" {
        handle_bridge_devices(app_state, payload);
        return;
    }

    // Bridge info topic - update permit join status
    if topic == "zigbee2mqtt/bridge/info" {
        handle_bridge_info(app_state, payload);
        return;
    }

    // Ignore other bridge topics (states, logs ...)
    if topic.starts_with("zigbee2mqtt/bridge/") {
        return;
    }

    // Device update topic - update device state
    let parts: Vec<&str> = topic.split('/').collect();
    /*
    Consider zigbee2mqtt/<device>
    Ignore:
        zigbee2mqtt/<device>/set
        zigbee2mqtt/<device>/get
        zigbee2mqtt/<device>/availability
    */
    if parts.len() == 2 && parts[0] == "zigbee2mqtt" {
        let device_id = parts[1];

        handle_device_update(app_state, device_id, payload);
    }
}

fn handle_wifi_devices(app_state: &AppState, _device_id: &str, payload: &str) {
    let Ok(json) = serde_json::from_str::<Value>(payload) else {
        return;
    };

    // Fields of a failed sensor are missing from the payload
    let value = |key: &str| json.get(key).and_then(|v| v.as_f64()).map(|v| v as f32);

    app_state.sensor_data.lock().unwrap().push(SensorData {
        timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        bmp280_temp: value("bmp_temp"),
        bmp280_pressure: value("bmp_press"),
        htu21d_temp: value("htu_temp"),
        htu21d_humidity: value("htu_hum"),
    });
}

pub async fn mqtt_setup(app_state: AppState) {
    let mut mqttoptions = MqttOptions::new("rust-client", MQTT_BROKER, MQTT_PORT);

    mqttoptions.set_keep_alive(Duration::from_secs(5));
    mqttoptions.set_max_packet_size(1024 * 1024, 1024 * 1024);

    let (client, mut eventloop) = AsyncClient::new(mqttoptions, 10);

    app_state
        .mqtt_client
        .lock()
        .unwrap()
        .replace(client.clone());

    tokio::spawn(async move {
        loop {
            match eventloop.poll().await {
                Ok(Event::Incoming(Packet::ConnAck(_))) => {
                    println!("MQTT connected");

                    // Not awaited here: this loop is what drains the client's queue
                    let client = client.clone();
                    tokio::spawn(async move {
                        if let Err(e) = subscribe_all(&client).await {
                            println!("MQTT subscribe error: {:?}", e);
                        }
                    });
                }

                Ok(Event::Incoming(Packet::Publish(p))) => {
                    match p.topic {
                        topic if topic.starts_with("zigbee2mqtt/") => {
                            // handle Zigbee2MQTT messages
                            let payload = String::from_utf8_lossy(&p.payload);

                            handle_zigbee_devices(&app_state, &topic, &payload);
                        }

                        // Retained messages are old readings sent back on subscription, they would
                        // be recorded with the current time
                        topic if topic.starts_with("sensors/") && !p.retain => {
                            // handle ESP32 sensors
                            let payload = String::from_utf8_lossy(&p.payload);

                            handle_wifi_devices(&app_state, &topic, &payload);
                        }

                        _ => {}
                    }
                }

                Ok(_) => {}

                Err(e) => {
                    println!("MQTT error: {:?}", e);

                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    });
}
