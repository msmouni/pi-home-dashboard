use serde::Serialize;

#[derive(Serialize, Debug, Default, Clone)]
pub struct SensorData {
    pub timestamp: String,
    pub bmp280_temp: Option<f32>,
    pub bmp280_pressure: Option<f32>,
    pub htu21d_temp: Option<f32>,
    pub htu21d_humidity: Option<f32>,
}
