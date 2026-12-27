mod routes;

use crate::{
    state::AppState,
    web::routes::{
        camera_move, camera_set_quality, camera_status, camera_stream, external_weather,
        get_sensors, handle_login, index, logout, show_login, zigbee_cancel_join,
        zigbee_get_devices, zigbee_permit_join, zigbee_permit_join_status, zigbee_refresh,
        zigbee_switch, PI_HOME_DASHBOARD_STATIC,
    },
};
use axum::{
    http::{header::CACHE_CONTROL, HeaderValue},
    middleware::map_response,
    response::Response,
    routing::{get, post},
    Router,
};
use std::io::Error;
use tokio::net::TcpListener;
use tower_http::services::ServeDir;

const PI_HOME_DASHBOARD_PORT: u16 = 3000;

pub struct App {
    pub service: Router,
    pub listener: TcpListener,
}

/// Make browsers check for a newer version of the static files on every page load. Otherwise they can
/// keep running old scripts with a new page after an update.
async fn revalidate_cache(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));

    response
}

pub async fn get_app(state: AppState) -> Result<App, Error> {
    let static_files = Router::new()
        .fallback_service(ServeDir::new(PI_HOME_DASHBOARD_STATIC))
        .layer(map_response(revalidate_cache));

    let service = Router::new()
        .route("/", get(index))
        .route("/zigbee/devices", get(zigbee_get_devices))
        .route("/zigbee/refresh", post(zigbee_refresh))
        .route(
            "/zigbee/permit_join",
            get(zigbee_permit_join_status).post(zigbee_permit_join),
        )
        .route("/zigbee/permit_join/cancel", post(zigbee_cancel_join))
        .route("/zigbee/{id}/{switch}", post(zigbee_switch))
        .route("/camera/status", get(camera_status))
        .route("/camera/stream", get(camera_stream))
        .route("/camera/quality/{quality}", post(camera_set_quality))
        .route("/camera/move/{direction}", post(camera_move))
        .route("/sensors", get(get_sensors))
        .route("/external-weather", get(external_weather))
        .route("/login", get(show_login).post(handle_login))
        .route("/logout", get(logout))
        .nest_service("/static", static_files)
        .with_state(state);

    // Run app, listening globally on port PI_HOME_DASHBOARD_PORT
    tokio::net::TcpListener::bind(format!("0.0.0.0:{}", PI_HOME_DASHBOARD_PORT))
        .await
        .map(|listener| App { service, listener })
}
