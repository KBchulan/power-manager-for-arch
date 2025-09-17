use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use tokio::fs as async_fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuInfo {
    pub cores: Vec<CoreInfo>,
    pub scaling_driver: String,
    pub current_governor: String,
    pub available_governors: Vec<String>,
    pub energy_preference: Option<String>,
    pub available_energy_preferences: Vec<String>,
    pub boost_enabled: Option<bool>,
    pub total_usage: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreInfo {
    pub core_id: u32,
    pub current_freq: u64,
    pub min_freq: u64,
    pub max_freq: u64,
    pub scaling_max_freq: u64,
    pub scaling_min_freq: u64,
    pub usage: Option<f64>,
    pub amd_pstate_highest_perf: Option<u32>,
    pub amd_pstate_lowest_nonlinear_freq: Option<u64>,
}

impl CpuInfo {
    pub async fn read() -> Result<Self> {
        let core_count = Self::get_core_count().await?;
        let mut cores = Vec::new();

        for core_id in 0..core_count {
            match Self::read_core_info(core_id).await {
                Ok(core) => cores.push(core),
                Err(e) => {
                    eprintln!("Warning: Failed to read core {}: {}", core_id, e);
                }
            }
        }

        if cores.is_empty() {
            return Err(anyhow!("No CPU cores found"));
        }

        let cpu0_path = "/sys/devices/system/cpu/cpu0/cpufreq";

        let scaling_driver = Self::read_cpu_file(cpu0_path, "scaling_driver")
            .await
            .unwrap_or_else(|_| "unknown".to_string())
            .trim()
            .to_string();

        let current_governor = Self::read_cpu_file(cpu0_path, "scaling_governor")
            .await
            .unwrap_or_else(|_| "unknown".to_string())
            .trim()
            .to_string();

        let available_governors = Self::read_cpu_file(cpu0_path, "scaling_available_governors")
            .await
            .unwrap_or_default()
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        let energy_preference = Self::read_cpu_file(cpu0_path, "energy_performance_preference")
            .await
            .ok()
            .map(|s| s.trim().to_string());

        let available_energy_preferences =
            Self::read_cpu_file(cpu0_path, "energy_performance_available_preferences")
                .await
                .unwrap_or_default()
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();

        let boost_enabled = Self::read_cpu_file(cpu0_path, "boost")
            .await
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok())
            .map(|v| v == 1);

        let total_usage = Self::calculate_total_cpu_usage().await.ok();

        Ok(CpuInfo {
            cores,
            scaling_driver,
            current_governor,
            available_governors,
            energy_preference,
            available_energy_preferences,
            boost_enabled,
            total_usage,
        })
    }

    async fn get_core_count() -> Result<u32> {
        let cpu_online = async_fs::read_to_string("/sys/devices/system/cpu/online").await?;
        let parts: Vec<&str> = cpu_online.trim().split('-').collect();
        if parts.len() == 2 {
            let max_cpu: u32 = parts[1].parse()?;
            Ok(max_cpu + 1)
        } else {
            Ok(1)
        }
    }

    async fn read_core_info(core_id: u32) -> Result<CoreInfo> {
        let cpufreq_path = format!("/sys/devices/system/cpu/cpu{}/cpufreq", core_id);

        let current_freq = Self::read_cpu_file(&cpufreq_path, "scaling_cur_freq")
            .await?
            .trim()
            .parse::<u64>()?;

        let min_freq = Self::read_cpu_file(&cpufreq_path, "cpuinfo_min_freq")
            .await?
            .trim()
            .parse::<u64>()?;

        let max_freq = Self::read_cpu_file(&cpufreq_path, "cpuinfo_max_freq")
            .await?
            .trim()
            .parse::<u64>()?;

        let scaling_max_freq = Self::read_cpu_file(&cpufreq_path, "scaling_max_freq")
            .await?
            .trim()
            .parse::<u64>()?;

        let scaling_min_freq = Self::read_cpu_file(&cpufreq_path, "scaling_min_freq")
            .await?
            .trim()
            .parse::<u64>()?;

        let amd_pstate_highest_perf = Self::read_cpu_file(&cpufreq_path, "amd_pstate_highest_perf")
            .await
            .ok()
            .and_then(|s| s.trim().parse().ok());

        let amd_pstate_lowest_nonlinear_freq =
            Self::read_cpu_file(&cpufreq_path, "amd_pstate_lowest_nonlinear_freq")
                .await
                .ok()
                .and_then(|s| s.trim().parse().ok());

        let usage = Self::read_cpu_usage(core_id).await.ok();

        Ok(CoreInfo {
            core_id,
            current_freq,
            min_freq,
            max_freq,
            scaling_max_freq,
            scaling_min_freq,
            usage,
            amd_pstate_highest_perf,
            amd_pstate_lowest_nonlinear_freq,
        })
    }

    async fn read_cpu_file(base_path: &str, filename: &str) -> Result<String> {
        let path = format!("{}/{}", base_path, filename);
        async_fs::read_to_string(&path)
            .await
            .map_err(|e| anyhow!("Failed to read {}: {}", path, e))
    }

    async fn read_cpu_usage(core_id: u32) -> Result<f64> {
        let stat_content = async_fs::read_to_string("/proc/stat").await?;

        for line in stat_content.lines() {
            if line.starts_with(&format!("cpu{} ", core_id)) {
                let fields: Vec<&str> = line.split_whitespace().collect();
                if fields.len() >= 5 {
                    let user: u64 = fields[1].parse().unwrap_or(0);
                    let nice: u64 = fields[2].parse().unwrap_or(0);
                    let system: u64 = fields[3].parse().unwrap_or(0);
                    let idle: u64 = fields[4].parse().unwrap_or(0);

                    let total = user + nice + system + idle;
                    let active = user + nice + system;

                    if total > 0 {
                        return Ok((active as f64 / total as f64) * 100.0);
                    }
                }
                break;
            }
        }

        Err(anyhow!("CPU usage not found for core {}", core_id))
    }

    async fn calculate_total_cpu_usage() -> Result<f64> {
        let stat_content = async_fs::read_to_string("/proc/stat").await?;

        if let Some(line) = stat_content.lines().find(|l| l.starts_with("cpu ")) {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 5 {
                let user: u64 = fields[1].parse().unwrap_or(0);
                let nice: u64 = fields[2].parse().unwrap_or(0);
                let system: u64 = fields[3].parse().unwrap_or(0);
                let idle: u64 = fields[4].parse().unwrap_or(0);

                let total = user + nice + system + idle;
                let active = user + nice + system;

                if total > 0 {
                    return Ok((active as f64 / total as f64) * 100.0);
                }
            }
        }

        Err(anyhow!("Total CPU usage calculation failed"))
    }
}
