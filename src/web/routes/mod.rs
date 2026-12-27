mod auth;
mod camera;
mod index;
mod sensors;
mod weather;
mod zigbee;

pub use auth::{handle_login, logout, show_login};
pub use camera::{camera_move, camera_set_quality, camera_status, camera_stream};
pub use index::index;
pub use sensors::get_sensors;
pub use weather::external_weather;
pub use zigbee::{
    zigbee_cancel_join, zigbee_get_devices, zigbee_permit_join, zigbee_permit_join_status,
    zigbee_refresh, zigbee_switch,
};

const PI_HOME_DASHBOARD_TEMPLATES: &str = "/usr/share/pi-home-dashboard/templates";
pub(super) const PI_HOME_DASHBOARD_STATIC: &str = "/usr/share/pi-home-dashboard/static";
