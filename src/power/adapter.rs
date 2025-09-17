use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::fs as async_fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterInfo {
    pub adapters: Vec<PowerAdapter>,
    pub ac_connected: bool,
    pub primary_adapter: Option<PowerAdapter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerAdapter {
    pub name: String,
    pub adapter_type: AdapterType,
    pub online: bool,
    pub voltage_now: Option<u64>,
    pub current_now: Option<i64>,
    pub power_now: Option<u64>,
    pub usb_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AdapterType {
    AC,
    USB,
    Wireless,
    Unknown,
}

impl AdapterInfo {
    pub async fn read() -> Result<Self> {
        let mut adapters = Vec::new();

        let power_supply_path = "/sys/class/power_supply";
        if !Path::new(power_supply_path).exists() {
            return Ok(AdapterInfo {
                adapters,
                ac_connected: false,
                primary_adapter: None,
            });
        }

        let mut entries = async_fs::read_dir(power_supply_path).await?;

        while let Some(entry) = entries.next_entry().await? {
            let name = entry.file_name().to_string_lossy().to_string();
            let adapter_path = entry.path();

            // Skip battery devices
            if name.starts_with("BAT") {
                continue;
            }

            // Read device type
            let type_path = adapter_path.join("type");
            if let Ok(device_type) = async_fs::read_to_string(&type_path).await {
                let device_type = device_type.trim();

                match device_type {
                    "Mains" | "AC" => {
                        if let Ok(adapter) = Self::read_adapter(&name, AdapterType::AC).await {
                            adapters.push(adapter);
                        }
                    }
                    "USB" => {
                        if let Ok(adapter) = Self::read_adapter(&name, AdapterType::USB).await {
                            adapters.push(adapter);
                        }
                    }
                    "Wireless" => {
                        if let Ok(adapter) = Self::read_adapter(&name, AdapterType::Wireless).await
                        {
                            adapters.push(adapter);
                        }
                    }
                    _ => {
                        // Try to read as unknown type
                        if let Ok(adapter) = Self::read_adapter(&name, AdapterType::Unknown).await {
                            adapters.push(adapter);
                        }
                    }
                }
            }
        }

        let ac_connected = adapters.iter().any(|a| a.online);
        let primary_adapter = adapters
            .iter()
            .find(|a| a.online && matches!(a.adapter_type, AdapterType::AC))
            .or_else(|| adapters.iter().find(|a| a.online))
            .cloned();

        Ok(AdapterInfo {
            adapters,
            ac_connected,
            primary_adapter,
        })
    }

    async fn read_adapter(name: &str, adapter_type: AdapterType) -> Result<PowerAdapter> {
        let adapter_path = format!("/sys/class/power_supply/{}", name);

        let online = Self::read_adapter_file(&adapter_path, "online")
            .await
            .unwrap_or_else(|_| "0".to_string())
            .trim()
            == "1";

        let voltage_now = Self::read_adapter_file(&adapter_path, "voltage_now")
            .await
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let current_now = Self::read_adapter_file(&adapter_path, "current_now")
            .await
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let power_now = Self::read_adapter_file(&adapter_path, "power_now")
            .await
            .ok()
            .and_then(|s| s.trim().parse().ok());

        // For USB adapters, try to get USB type information
        let usb_type = if matches!(adapter_type, AdapterType::USB) {
            Self::read_adapter_file(&adapter_path, "usb_type")
                .await
                .ok()
                .map(|s| s.trim().to_string())
        } else {
            None
        };

        Ok(PowerAdapter {
            name: name.to_string(),
            adapter_type,
            online,
            voltage_now,
            current_now,
            power_now,
            usb_type,
        })
    }

    async fn read_adapter_file(base_path: &str, filename: &str) -> Result<String> {
        let path = format!("{}/{}", base_path, filename);
        async_fs::read_to_string(&path)
            .await
            .map_err(|e| anyhow!("Failed to read {}: {}", path, e))
    }
}

impl AdapterInfo {
    pub fn get_total_power(&self) -> Option<u64> {
        let total: u64 = self
            .adapters
            .iter()
            .filter(|a| a.online)
            .filter_map(|a| a.power_now)
            .sum();

        if total > 0 { Some(total) } else { None }
    }

    pub fn get_connected_adapters(&self) -> Vec<&PowerAdapter> {
        self.adapters.iter().filter(|a| a.online).collect()
    }

    pub fn is_fast_charging(&self) -> bool {
        self.adapters.iter().filter(|a| a.online).any(|a| {
            if let Some(power) = a.power_now {
                // Consider fast charging if power > 60W
                power > 60_000_000 // Power is in micro-watts
            } else {
                false
            }
        })
    }
}

impl std::fmt::Display for AdapterType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AdapterType::AC => write!(f, "AC"),
            AdapterType::USB => write!(f, "USB"),
            AdapterType::Wireless => write!(f, "Wireless"),
            AdapterType::Unknown => write!(f, "Unknown"),
        }
    }
}
