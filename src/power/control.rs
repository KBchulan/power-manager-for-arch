use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use tokio::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CpuGovernor {
    Performance,
    PowerSave,
}

impl CpuGovernor {
    pub fn as_str(&self) -> &'static str {
        match self {
            CpuGovernor::Performance => "performance",
            CpuGovernor::PowerSave => "powersave",
        }
    }

    #[allow(dead_code)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim() {
            "performance" => Some(CpuGovernor::Performance),
            "powersave" => Some(CpuGovernor::PowerSave),
            _ => None,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            CpuGovernor::Performance => "性能模式",
            CpuGovernor::PowerSave => "省电模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnergyPreference {
    Default,
    Performance,
    BalancePerformance,
    BalancePower,
    Power,
}

impl EnergyPreference {
    pub fn as_str(&self) -> &'static str {
        match self {
            EnergyPreference::Default => "default",
            EnergyPreference::Performance => "performance",
            EnergyPreference::BalancePerformance => "balance_performance",
            EnergyPreference::BalancePower => "balance_power",
            EnergyPreference::Power => "power",
        }
    }

    #[allow(dead_code)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim() {
            "default" => Some(EnergyPreference::Default),
            "performance" => Some(EnergyPreference::Performance),
            "balance_performance" => Some(EnergyPreference::BalancePerformance),
            "balance_power" => Some(EnergyPreference::BalancePower),
            "power" => Some(EnergyPreference::Power),
            _ => None,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            EnergyPreference::Default => "默认",
            EnergyPreference::Performance => "性能优先",
            EnergyPreference::BalancePerformance => "平衡性能",
            EnergyPreference::BalancePower => "平衡省电",
            EnergyPreference::Power => "极致省电",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            EnergyPreference::Default => "系统默认设置",
            EnergyPreference::Performance => "最高性能，最高功耗",
            EnergyPreference::BalancePerformance => "偏向性能的平衡",
            EnergyPreference::BalancePower => "偏向省电的平衡",
            EnergyPreference::Power => "最大省电，性能适中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    Performance,
    Balanced,
    PowerSaver,
    UltraSaver,
    Custom,
}

impl PowerMode {
    pub fn display_name(&self) -> &'static str {
        match self {
            PowerMode::Performance => "高性能模式",
            PowerMode::Balanced => "平衡模式",
            PowerMode::PowerSaver => "省电模式",
            PowerMode::UltraSaver => "极致省电",
            PowerMode::Custom => "自定义模式",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            PowerMode::Performance => "游戏、编译、视频处理",
            PowerMode::Balanced => "日常办公、编程、网页浏览",
            PowerMode::PowerSaver => "电池使用、轻量任务",
            PowerMode::UltraSaver => "电池紧急情况",
            PowerMode::Custom => "自定义Governor+EPP组合",
        }
    }

    pub fn get_config(&self) -> (CpuGovernor, EnergyPreference, bool) {
        match self {
            PowerMode::Performance => (
                CpuGovernor::Performance,
                EnergyPreference::Performance,
                true,
            ),
            PowerMode::Balanced => (
                CpuGovernor::PowerSave,
                EnergyPreference::BalancePerformance,
                true,
            ),
            PowerMode::PowerSaver => (CpuGovernor::PowerSave, EnergyPreference::Power, true),
            PowerMode::UltraSaver => (CpuGovernor::PowerSave, EnergyPreference::Power, false),
            PowerMode::Custom => panic!("Custom mode should not use get_config()"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PowerConfig {
    pub governor: CpuGovernor,
    pub energy_preference: EnergyPreference,
    pub boost_enabled: bool,
}

impl PowerConfig {
    pub fn new(
        governor: CpuGovernor,
        energy_preference: EnergyPreference,
        boost_enabled: bool,
    ) -> Self {
        Self {
            governor,
            energy_preference,
            boost_enabled,
        }
    }

    pub fn from_mode(mode: PowerMode) -> Self {
        let (governor, energy_preference, boost_enabled) = mode.get_config();
        Self::new(governor, energy_preference, boost_enabled)
    }
}

pub struct PowerController;

impl PowerController {
    pub async fn apply_config(config: &PowerConfig) -> Result<String> {
        let mut messages = Vec::new();

        // 设置CPU调频策略
        let governor_result = Self::set_cpu_governor(config.governor).await;
        match governor_result {
            Ok(msg) => messages.push(msg),
            Err(e) => return Err(e),
        }

        // 设置能效偏好
        let epp_result = Self::set_energy_preference(config.energy_preference).await;
        match epp_result {
            Ok(msg) => messages.push(msg),
            Err(e) => return Err(e),
        }

        // 设置Boost状态
        let boost_result = Self::set_boost_state(config.boost_enabled).await;
        match boost_result {
            Ok(msg) => messages.push(msg),
            Err(e) => return Err(e),
        }

        Ok(messages.join("\n"))
    }

    pub async fn apply_mode(mode: PowerMode) -> Result<String> {
        let config = PowerConfig::from_mode(mode);
        Self::apply_config(&config).await
    }

    async fn set_cpu_governor(governor: CpuGovernor) -> Result<String> {
        let output = Command::new("sudo")
            .args(["cpupower", "frequency-set", "-g", governor.as_str()])
            .output()
            .await?;

        if output.status.success() {
            Ok(format!("✅ CPU调频策略: {}", governor.display_name()))
        } else {
            let error = String::from_utf8_lossy(&output.stderr);
            Err(anyhow!("设置CPU调频策略失败: {}", error))
        }
    }

    async fn set_energy_preference(preference: EnergyPreference) -> Result<String> {
        let cmd = format!(
            "echo '{}' | sudo tee /sys/devices/system/cpu/cpu*/cpufreq/energy_performance_preference > /dev/null",
            preference.as_str()
        );

        let output = Command::new("sh")
            .args(["-c", &cmd])
            .output()
            .await?;

        if output.status.success() {
            Ok(format!("✅ 能效偏好: {}", preference.display_name()))
        } else {
            let error = String::from_utf8_lossy(&output.stderr);
            Err(anyhow!("设置能效偏好失败: {}", error))
        }
    }

    async fn set_boost_state(enabled: bool) -> Result<String> {
        let state = if enabled { "1" } else { "0" };
        let cmd = format!(
            "echo '{}' | sudo tee /sys/devices/system/cpu/cpufreq/boost > /dev/null",
            state
        );

        let output = Command::new("sh").args(["-c", &cmd]).output().await?;

        if output.status.success() {
            let status = if enabled { "启用" } else { "禁用" };
            Ok(format!("✅ CPU Boost: {}", status))
        } else {
            let error = String::from_utf8_lossy(&output.stderr);
            Err(anyhow!("设置Boost状态失败: {}", error))
        }
    }

    pub async fn check_permissions() -> Result<()> {
        // 检查cpupower是否可用
        let cpupower_check = Command::new("which").arg("cpupower").output().await?;

        if !cpupower_check.status.success() {
            return Err(anyhow!(
                "❌ 未找到cpupower工具\n请安装: sudo pacman -S cpupower"
            ));
        }

        // 检查sudo权限（非交互式检查）
        let sudo_check = Command::new("sudo").args(["-n", "true"]).output().await?;

        if !sudo_check.status.success() {
            return Err(anyhow!("❌ 需要sudo权限\n提示: 可配置免密码sudo提升体验"));
        }

        Ok(())
    }

    pub fn get_all_governors() -> Vec<CpuGovernor> {
        vec![CpuGovernor::Performance, CpuGovernor::PowerSave]
    }

    pub fn get_all_energy_preferences() -> Vec<EnergyPreference> {
        vec![
            EnergyPreference::Default,
            EnergyPreference::Performance,
            EnergyPreference::BalancePerformance,
            EnergyPreference::BalancePower,
            EnergyPreference::Power,
        ]
    }

    pub fn get_all_power_modes() -> Vec<PowerMode> {
        vec![
            PowerMode::Performance,
            PowerMode::Balanced,
            PowerMode::PowerSaver,
            PowerMode::UltraSaver,
            PowerMode::Custom,
        ]
    }
}
