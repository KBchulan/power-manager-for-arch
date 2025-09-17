use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub name: String,
    pub present: bool,
    pub status: BatteryStatus,
    pub capacity: u8,
    pub capacity_level: String,
    pub energy_now: Option<u64>,
    pub energy_full: Option<u64>,
    pub energy_full_design: Option<u64>,
    pub power_now: Option<u64>,
    pub voltage_now: Option<u64>,
    pub voltage_min_design: Option<u64>,
    pub cycle_count: Option<u32>,
    pub manufacturer: Option<String>,
    pub model_name: Option<String>,
    pub serial_number: Option<String>,
    pub technology: Option<String>,
    pub health_percentage: Option<f64>,
    pub time_to_empty: Option<String>,
    pub time_to_full: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BatteryStatus {
    Charging,
    Discharging,
    NotCharging,
    Full,
    Unknown,
}

impl BatteryInfo {
    pub fn read() -> Result<Self> {
        let battery_path = "/sys/class/power_supply/BAT1";

        if !std::path::Path::new(battery_path).exists() {
            return Err(anyhow!("Battery BAT1 not found"));
        }

        let name = "BAT1".to_string();
        let present = read_battery_file(battery_path, "present")?.trim() == "1";

        if !present {
            return Err(anyhow!("Battery not present"));
        }

        let status = match read_battery_file(battery_path, "status")?.trim() {
            "Charging" => BatteryStatus::Charging,
            "Discharging" => BatteryStatus::Discharging,
            "Not charging" => BatteryStatus::NotCharging,
            "Full" => BatteryStatus::Full,
            _ => BatteryStatus::Unknown,
        };

        let capacity = read_battery_file(battery_path, "capacity")?
            .trim()
            .parse::<u8>()
            .unwrap_or(0);

        let capacity_level = read_battery_file(battery_path, "capacity_level")
            .unwrap_or_default()
            .trim()
            .to_string();

        let energy_now = read_battery_file(battery_path, "energy_now")
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let energy_full = read_battery_file(battery_path, "energy_full")
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let energy_full_design = read_battery_file(battery_path, "energy_full_design")
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let power_now = read_battery_file(battery_path, "power_now")
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let voltage_now = read_battery_file(battery_path, "voltage_now")
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let voltage_min_design = read_battery_file(battery_path, "voltage_min_design")
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let cycle_count = read_battery_file(battery_path, "cycle_count")
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let manufacturer = read_battery_file(battery_path, "manufacturer")
            .ok()
            .map(|s| s.trim().to_string());

        let model_name = read_battery_file(battery_path, "model_name")
            .ok()
            .map(|s| s.trim().to_string());

        let serial_number = read_battery_file(battery_path, "serial_number")
            .ok()
            .map(|s| s.trim().to_string());

        let technology = read_battery_file(battery_path, "technology")
            .ok()
            .map(|s| s.trim().to_string());

        let health_percentage =
            if let (Some(full), Some(design)) = (energy_full, energy_full_design) {
                Some((full as f64 / design as f64) * 100.0)
            } else {
                None
            };

        let time_to_empty = if matches!(status, BatteryStatus::Discharging) {
            if let (Some(energy), Some(power)) = (energy_now, power_now) {
                if power > 0 {
                    let hours = energy as f64 / power as f64;
                    Some(format!("{:.1}h", hours))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let time_to_full = if matches!(status, BatteryStatus::Charging) {
            if let (Some(energy), Some(full), Some(power)) = (energy_now, energy_full, power_now) {
                if power > 0 && full > energy {
                    let hours = (full - energy) as f64 / power as f64;
                    Some(format!("{:.1}h", hours))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        Ok(BatteryInfo {
            name,
            present,
            status,
            capacity,
            capacity_level,
            energy_now,
            energy_full,
            energy_full_design,
            power_now,
            voltage_now,
            voltage_min_design,
            cycle_count,
            manufacturer,
            model_name,
            serial_number,
            technology,
            health_percentage,
            time_to_empty,
            time_to_full,
        })
    }
}

fn read_battery_file(battery_path: &str, filename: &str) -> Result<String> {
    let path = format!("{}/{}", battery_path, filename);
    fs::read_to_string(&path).map_err(|e| anyhow!("Failed to read {}: {}", path, e))
}
