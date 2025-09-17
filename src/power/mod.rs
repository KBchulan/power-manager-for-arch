pub mod adapter;
pub mod battery;
pub mod control;
pub mod cpu;
pub mod thermal;

use anyhow::Result;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerInfo {
    pub timestamp: DateTime<Local>,
    pub battery: Option<battery::BatteryInfo>,
    pub cpu: cpu::CpuInfo,
    pub thermal: thermal::ThermalInfo,
    pub adapter: adapter::AdapterInfo,
}

impl PowerInfo {
    pub async fn collect_all() -> Result<Self> {
        let timestamp = Local::now();

        let battery = battery::BatteryInfo::read().ok();
        let cpu = cpu::CpuInfo::read().await?;
        let thermal = thermal::ThermalInfo::read().await?;
        let adapter = adapter::AdapterInfo::read().await?;

        Ok(PowerInfo {
            timestamp,
            battery,
            cpu,
            thermal,
            adapter,
        })
    }
}
