use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::fs as async_fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermalInfo {
    pub zones: Vec<ThermalZone>,
    pub cooling_devices: Vec<CoolingDevice>,
    pub cpu_temp: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub system_temp: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermalZone {
    pub zone_id: u32,
    pub zone_type: String,
    pub temperature: Option<f64>,
    pub critical_temp: Option<f64>,
    pub hot_temp: Option<f64>,
    pub trip_points: Vec<TripPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TripPoint {
    pub trip_id: u32,
    pub trip_type: String,
    pub temperature: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoolingDevice {
    pub device_id: u32,
    pub device_type: String,
    pub current_state: Option<u32>,
    pub max_state: Option<u32>,
}

impl ThermalInfo {
    pub async fn read() -> Result<Self> {
        let mut zones = Vec::new();
        let mut cooling_devices = Vec::new();

        // Read thermal zones
        let thermal_zones_path = "/sys/class/thermal";
        if Path::new(thermal_zones_path).exists() {
            let mut entries = async_fs::read_dir(thermal_zones_path).await?;

            while let Some(entry) = entries.next_entry().await? {
                let name = entry.file_name().to_string_lossy().to_string();

                if name.starts_with("thermal_zone") {
                    if let Some(zone_id_str) = name.strip_prefix("thermal_zone") {
                        if let Ok(zone_id) = zone_id_str.parse::<u32>() {
                            if let Ok(zone) = Self::read_thermal_zone(zone_id).await {
                                zones.push(zone);
                            }
                        }
                    }
                } else if name.starts_with("cooling_device") {
                    if let Some(device_id_str) = name.strip_prefix("cooling_device") {
                        if let Ok(device_id) = device_id_str.parse::<u32>() {
                            if let Ok(device) = Self::read_cooling_device(device_id).await {
                                cooling_devices.push(device);
                            }
                        }
                    }
                }
            }
        }

        // Identify specific temperature types
        let cpu_temp = Self::find_temperature_by_type(&zones, &["cpu", "x86_pkg_temp", "coretemp"]);
        let gpu_temp = Self::find_temperature_by_type(&zones, &["gpu", "radeon", "amdgpu"]);
        let system_temp = Self::find_temperature_by_type(&zones, &["acpi", "system"]);

        Ok(ThermalInfo {
            zones,
            cooling_devices,
            cpu_temp,
            gpu_temp,
            system_temp,
        })
    }

    async fn read_thermal_zone(zone_id: u32) -> Result<ThermalZone> {
        let zone_path = format!("/sys/class/thermal/thermal_zone{}", zone_id);

        let zone_type = Self::read_thermal_file(&zone_path, "type")
            .await
            .unwrap_or_else(|_| format!("zone_{}", zone_id))
            .trim()
            .to_string();

        let temperature = Self::read_thermal_file(&zone_path, "temp")
            .await
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .map(|temp_milli| temp_milli as f64 / 1000.0);

        let critical_temp = Self::read_thermal_file(&zone_path, "trip_point_0_temp")
            .await
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .map(|temp_milli| temp_milli as f64 / 1000.0);

        let hot_temp = Self::read_thermal_file(&zone_path, "trip_point_1_temp")
            .await
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .map(|temp_milli| temp_milli as f64 / 1000.0);

        // Read trip points
        let mut trip_points = Vec::new();
        for i in 0..10 {
            // Usually there are no more than 10 trip points
            let trip_temp_path = format!("trip_point_{}_temp", i);
            let trip_type_path = format!("trip_point_{}_type", i);

            if let (Ok(temp_str), Ok(type_str)) = (
                Self::read_thermal_file(&zone_path, &trip_temp_path).await,
                Self::read_thermal_file(&zone_path, &trip_type_path).await,
            ) {
                if let Ok(temp_milli) = temp_str.trim().parse::<i64>() {
                    trip_points.push(TripPoint {
                        trip_id: i,
                        trip_type: type_str.trim().to_string(),
                        temperature: Some(temp_milli as f64 / 1000.0),
                    });
                }
            } else {
                break;
            }
        }

        Ok(ThermalZone {
            zone_id,
            zone_type,
            temperature,
            critical_temp,
            hot_temp,
            trip_points,
        })
    }

    async fn read_cooling_device(device_id: u32) -> Result<CoolingDevice> {
        let device_path = format!("/sys/class/thermal/cooling_device{}", device_id);

        let device_type = Self::read_thermal_file(&device_path, "type")
            .await
            .unwrap_or_else(|_| format!("device_{}", device_id))
            .trim()
            .to_string();

        let current_state = Self::read_thermal_file(&device_path, "cur_state")
            .await
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let max_state = Self::read_thermal_file(&device_path, "max_state")
            .await
            .ok()
            .and_then(|s| s.trim().parse().ok());

        Ok(CoolingDevice {
            device_id,
            device_type,
            current_state,
            max_state,
        })
    }

    async fn read_thermal_file(base_path: &str, filename: &str) -> Result<String> {
        let path = format!("{}/{}", base_path, filename);
        async_fs::read_to_string(&path)
            .await
            .map_err(|e| anyhow!("Failed to read {}: {}", path, e))
    }

    fn find_temperature_by_type(zones: &[ThermalZone], types: &[&str]) -> Option<f64> {
        for zone in zones {
            for type_name in types {
                if zone.zone_type.to_lowercase().contains(type_name) {
                    if let Some(temp) = zone.temperature {
                        return Some(temp);
                    }
                }
            }
        }
        None
    }
}

impl ThermalInfo {
    pub fn get_max_temperature(&self) -> Option<f64> {
        self.zones
            .iter()
            .filter_map(|zone| zone.temperature)
            .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    }
}
