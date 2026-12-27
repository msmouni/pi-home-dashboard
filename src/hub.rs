//! Client of pi-home-hub, which provides the sensors and devices.
//! The messages are described in docs/PROTOCOL.md of pi-home-hub.

use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    env, io,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::UnixStream,
    sync::{mpsc, oneshot},
    time::{sleep, timeout},
};

const DEFAULT_SOCKET: &str = "/run/pi-home/hub.sock";
const SOCKET_VARIABLE: &str = "PI_HOME_HUB_SOCKET";

const RECONNECT_DELAY: Duration = Duration::from_secs(1);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const UNAVAILABLE: &str = "pi-home-hub is not available";

#[derive(Debug)]
pub struct Hub {
    socket: PathBuf,
    state: Mutex<State>,
    last_request: AtomicU64, // never reset, so that late results can't be mixed up
}

/// Emptied when the connection is lost
#[derive(Debug, Default)]
struct State {
    /// Latest messages received, by id. They are forwarded as they are to the browser.
    sensors: BTreeMap<String, Value>,
    devices: BTreeMap<String, Value>,
    permit_join_end: Option<i64>, // Unix time in ms, None when joining is disabled

    commands: Option<mpsc::Sender<String>>, // None while disconnected
    results: HashMap<u64, oneshot::Sender<Value>>,
}

/// Start the connection to the hub, made again each time it is lost.
pub fn hub_setup() -> Arc<Hub> {
    let socket = env::var_os(SOCKET_VARIABLE).unwrap_or_else(|| DEFAULT_SOCKET.into());

    Hub::start(socket.into())
}

impl Hub {
    fn start(socket: PathBuf) -> Arc<Self> {
        let hub = Arc::new(Self {
            socket,
            state: Mutex::default(),
            last_request: AtomicU64::default(),
        });

        tokio::spawn({
            let hub = hub.clone();
            async move {
                let mut failing = false; // to log errors once
                loop {
                    let result = hub.run_connection(&mut failing).await;
                    *hub.state() = State::default();

                    if let Err(err) = result {
                        if !failing {
                            eprintln!("Connection to pi-home-hub: {err}");
                            failing = true;
                        }
                    }
                    sleep(RECONNECT_DELAY).await;
                }
            }
        });

        hub
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    async fn run_connection(&self, failing: &mut bool) -> io::Result<()> {
        let (reader, mut writer) = UnixStream::connect(&self.socket).await?.into_split();
        let mut lines = BufReader::new(reader).lines();
        let (sender, mut commands) = mpsc::channel::<String>(16);

        writer.write_all(b"{\"cmd\":\"subscribe\"}\n").await?;
        self.state().commands = Some(sender);
        *failing = false;

        loop {
            tokio::select! {
                line = lines.next_line() => match line? {
                    Some(line) => self.handle_message(&line),
                    None => return Err(io::ErrorKind::ConnectionReset.into()),
                },
                Some(command) = commands.recv() => writer.write_all(command.as_bytes()).await?,
            }
        }
    }

    fn handle_message(&self, line: &str) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            eprintln!("Invalid message from pi-home-hub");
            return;
        };
        let id = message["id"].as_str().unwrap_or_default().to_string();
        let mut state = self.state();

        match message["type"].as_str().unwrap_or_default() {
            "sensor" => {
                state.sensors.insert(id, message);
            }
            "device" => {
                state.devices.insert(id, message);
            }
            "device_removed" => {
                state.devices.remove(&id);
            }
            "zigbee" => state.permit_join_end = message["permit_join_end"].as_i64(),
            "result" => {
                let waiting = message["req"]
                    .as_u64()
                    .and_then(|req| state.results.remove(&req));
                if let Some(waiting) = waiting {
                    let _ = waiting.send(message); // may have timed out
                }
            }
            _ => {}
        }
    }

    pub fn devices(&self) -> Vec<Value> {
        self.state().devices.values().cloned().collect()
    }

    pub fn permit_join_end(&self) -> Option<i64> {
        self.state().permit_join_end
    }

    /// Sensors, with their readings since a time in a `history` field
    pub async fn sensors_with_history(&self, since: i64) -> Vec<Value> {
        let mut sensors: Vec<Value> = self.state().sensors.values().cloned().collect();

        for sensor in &mut sensors {
            let command = json!({"cmd": "history", "sensor": sensor["id"], "since": since});
            sensor["history"] = match self.request(command).await {
                Ok(mut result) => result["readings"].take(),
                Err(_) => json!([]),
            };
        }

        sensors
    }

    /// Send a command, and wait for its result.
    pub async fn request(&self, mut command: Value) -> Result<Value, String> {
        let (sender, result) = oneshot::channel();
        let req = self.last_request.fetch_add(1, Ordering::Relaxed);
        command["req"] = req.into();

        let commands = {
            let mut state = self.state();
            let commands = state.commands.clone().ok_or(UNAVAILABLE)?;
            state.results.insert(req, sender);
            commands
        };

        let answer = async {
            commands.send(format!("{command}\n")).await.ok()?;
            result.await.ok()
        };

        match timeout(REQUEST_TIMEOUT, answer).await {
            Ok(Some(result)) if result["ok"] == true => Ok(result),
            Ok(Some(result)) => Err(result["error"]
                .as_str()
                .unwrap_or("unknown error")
                .to_string()),
            Ok(None) => Err(UNAVAILABLE.into()),
            Err(_) => {
                self.state().results.remove(&req);
                Err("no answer from pi-home-hub".into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::UnixListener;

    async fn wait_for(condition: impl Fn() -> bool) {
        for _ in 0..300 {
            if condition() {
                return;
            }
            sleep(Duration::from_millis(10)).await;
        }
        panic!("timeout");
    }

    #[tokio::test]
    async fn follows_the_hub() {
        let socket = env::temp_dir().join(format!("pi-home-dashboard-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let hub = Hub::start(socket.clone());

        let (stream, _) = listener.accept().await.unwrap();
        let (reader, mut writer) = stream.into_split();
        let mut requests = BufReader::new(reader).lines();

        let request = requests.next_line().await.unwrap().unwrap();
        assert_eq!(request, r#"{"cmd":"subscribe"}"#);

        writer
            .write_all(
                br#"{"type":"device","id":"a","on":true}
{"type":"device","id":"b","on":false}
{"type":"device_removed","id":"a"}
{"type":"something_new"}
{"type":"zigbee","online":true,"permit_join_end":12}
"#,
            )
            .await
            .unwrap();
        wait_for(|| hub.permit_join_end() == Some(12)).await;
        assert_eq!(hub.devices().len(), 1);
        assert_eq!(hub.devices()[0]["id"], "b");

        // Results can come in any order
        let answers = async {
            let first: Value =
                serde_json::from_str(&requests.next_line().await.unwrap().unwrap()).unwrap();
            let second: Value =
                serde_json::from_str(&requests.next_line().await.unwrap().unwrap()).unwrap();
            let text = format!(
                "{}\n{}\n",
                json!({"type": "result", "req": second["req"], "ok": false, "error": "refused"}),
                json!({"type": "result", "req": first["req"], "ok": true}),
            );
            writer.write_all(text.as_bytes()).await.unwrap();
        };
        let (first, second, ()) = tokio::join!(
            hub.request(json!({"cmd": "refresh"})),
            hub.request(json!({"cmd": "refresh"})),
            answers
        );
        assert!(first.is_ok());
        assert_eq!(second, Err("refused".into()));

        // The state is not shown anymore once disconnected, until connected again
        drop((requests, writer));
        wait_for(|| hub.devices().is_empty()).await;
        assert_eq!(
            hub.request(json!({"cmd": "refresh"})).await,
            Err(UNAVAILABLE.into())
        );
        assert!(timeout(Duration::from_secs(3), listener.accept())
            .await
            .is_ok());

        let _ = std::fs::remove_file(&socket);
    }
}
