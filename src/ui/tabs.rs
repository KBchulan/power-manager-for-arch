use crate::power::PowerInfo;
use crate::ui::widgets::*;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
};

pub fn render_overview(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8), // Battery section
            Constraint::Length(6), // CPU section
            Constraint::Min(6),    // Power & Thermal section
        ])
        .split(area);

    render_battery_summary(frame, chunks[0], power_info);
    render_cpu_summary(frame, chunks[1], power_info);

    let bottom_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[2]);

    render_power_summary(frame, bottom_chunks[0], power_info);
    render_thermal_summary(frame, bottom_chunks[1], power_info);
}

fn render_battery_summary(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    if let Some(ref battery) = power_info.battery {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(40), // Battery gauge
                Constraint::Percentage(60), // Battery info
            ])
            .split(area);

        // Battery gauge
        let battery_color = get_battery_color(battery.capacity);
        let gauge = create_gauge("电池电量", battery.capacity as u16, battery_color);
        frame.render_widget(gauge, chunks[0]);

        // Battery status info
        let mut info_lines = vec![
            Line::from(vec![
                Span::styled("状态: ", Style::default().fg(Color::Cyan)),
                Span::raw(match battery.status {
                    crate::power::battery::BatteryStatus::Charging => "充电中",
                    crate::power::battery::BatteryStatus::Discharging => "放电中",
                    crate::power::battery::BatteryStatus::Full => "已满",
                    crate::power::battery::BatteryStatus::NotCharging => "未充电",
                    crate::power::battery::BatteryStatus::Unknown => "未知",
                }),
            ]),
            Line::from(vec![
                Span::styled("制造商: ", Style::default().fg(Color::Cyan)),
                Span::raw(battery.manufacturer.as_deref().unwrap_or("未知")),
            ]),
        ];

        if let Some(ref time) = battery.time_to_empty {
            info_lines.push(Line::from(vec![
                Span::styled("剩余时间: ", Style::default().fg(Color::Cyan)),
                Span::raw(time),
            ]));
        }

        if let Some(ref time) = battery.time_to_full {
            info_lines.push(Line::from(vec![
                Span::styled("充满时间: ", Style::default().fg(Color::Cyan)),
                Span::raw(time),
            ]));
        }

        if let Some(health) = battery.health_percentage {
            info_lines.push(Line::from(vec![
                Span::styled("健康度: ", Style::default().fg(Color::Cyan)),
                Span::raw(format!("{:.1}%", health)),
            ]));
        }

        let battery_info = create_info_block("电池信息", info_lines);
        frame.render_widget(battery_info, chunks[1]);
    } else {
        let no_battery = Paragraph::new("未检测到电池")
            .block(Block::default().borders(Borders::ALL).title("电池信息"))
            .style(Style::default().fg(Color::Gray));
        frame.render_widget(no_battery, area);
    }
}

fn render_cpu_summary(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30), // CPU usage
            Constraint::Percentage(70), // CPU info
        ])
        .split(area);

    // CPU usage gauge
    let cpu_usage = power_info.cpu.total_usage.unwrap_or(0.0) as u16;
    let usage_color = if cpu_usage > 80 {
        Color::Red
    } else if cpu_usage > 50 {
        Color::Yellow
    } else {
        Color::Green
    };
    let usage_gauge = create_gauge("CPU使用率", cpu_usage, usage_color);
    frame.render_widget(usage_gauge, chunks[0]);

    // CPU info
    let avg_freq = if !power_info.cpu.cores.is_empty() {
        let total_freq: u64 = power_info.cpu.cores.iter().map(|c| c.current_freq).sum();
        total_freq / power_info.cpu.cores.len() as u64
    } else {
        0
    };

    let (freq_val, freq_unit) = format_frequency(avg_freq);

    let info_lines = vec![
        Line::from(vec![
            Span::styled("核心数: ", Style::default().fg(Color::Cyan)),
            Span::raw(power_info.cpu.cores.len().to_string()),
        ]),
        Line::from(vec![
            Span::styled("平均频率: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{:.2} {}", freq_val, freq_unit)),
        ]),
        Line::from(vec![
            Span::styled("调频策略: ", Style::default().fg(Color::Cyan)),
            Span::raw(&power_info.cpu.current_governor),
        ]),
        Line::from(vec![
            Span::styled("能效偏好: ", Style::default().fg(Color::Cyan)),
            Span::raw(
                power_info
                    .cpu
                    .energy_preference
                    .as_deref()
                    .unwrap_or("未设置"),
            ),
        ]),
    ];

    let cpu_info = create_info_block("处理器信息", info_lines);
    frame.render_widget(cpu_info, chunks[1]);
}

fn render_power_summary(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    let mut items = Vec::new();

    items.push(ListItem::new(Line::from(vec![
        Span::styled("AC电源: ", Style::default().fg(Color::Cyan)),
        Span::styled(
            if power_info.adapter.ac_connected {
                "已连接"
            } else {
                "未连接"
            },
            if power_info.adapter.ac_connected {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Red)
            },
        ),
    ])));

    items.push(ListItem::new(Line::from(vec![
        Span::styled("活跃适配器: ", Style::default().fg(Color::Cyan)),
        Span::raw(
            power_info
                .adapter
                .get_connected_adapters()
                .len()
                .to_string(),
        ),
    ])));

    if let Some(total_power) = power_info.adapter.get_total_power() {
        let (power_val, power_unit) = format_power(total_power);
        items.push(ListItem::new(Line::from(vec![
            Span::styled("总功率: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{:.1} {}", power_val, power_unit)),
        ])));
    }

    if power_info.adapter.is_fast_charging() {
        items.push(ListItem::new(Line::from(vec![
            Span::styled("快速充电: ", Style::default().fg(Color::Cyan)),
            Span::styled("是", Style::default().fg(Color::Green)),
        ])));
    }

    let power_list =
        List::new(items).block(Block::default().borders(Borders::ALL).title("电源状态"));

    frame.render_widget(power_list, area);
}

fn render_thermal_summary(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    let mut items = Vec::new();

    items.push(ListItem::new(Line::from(vec![
        Span::styled("温度传感器: ", Style::default().fg(Color::Cyan)),
        Span::raw(power_info.thermal.zones.len().to_string()),
    ])));

    if let Some(cpu_temp) = power_info.thermal.cpu_temp {
        let temp_color = get_temperature_color(cpu_temp);
        items.push(ListItem::new(Line::from(vec![
            Span::styled("CPU温度: ", Style::default().fg(Color::Cyan)),
            Span::styled(
                format!("{:.1}°C", cpu_temp),
                Style::default().fg(temp_color),
            ),
        ])));
    }

    if let Some(gpu_temp) = power_info.thermal.gpu_temp {
        let temp_color = get_temperature_color(gpu_temp);
        items.push(ListItem::new(Line::from(vec![
            Span::styled("GPU温度: ", Style::default().fg(Color::Cyan)),
            Span::styled(
                format!("{:.1}°C", gpu_temp),
                Style::default().fg(temp_color),
            ),
        ])));
    }

    if let Some(max_temp) = power_info.thermal.get_max_temperature() {
        let temp_color = get_temperature_color(max_temp);
        items.push(ListItem::new(Line::from(vec![
            Span::styled("最高温度: ", Style::default().fg(Color::Cyan)),
            Span::styled(
                format!("{:.1}°C", max_temp),
                Style::default().fg(temp_color),
            ),
        ])));
    }

    let thermal_list =
        List::new(items).block(Block::default().borders(Borders::ALL).title("温度状态"));

    frame.render_widget(thermal_list, area);
}

pub fn render_battery(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    if let Some(ref battery) = power_info.battery {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(8), // Gauge and basic info
                Constraint::Min(0),    // Detailed info
            ])
            .split(area);

        // Top section with gauge and basic info
        let top_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(30), // Gauge
                Constraint::Percentage(70), // Basic info
            ])
            .split(chunks[0]);

        // Battery gauge
        let battery_color = get_battery_color(battery.capacity);
        let battery_title = format!("电池电量 - {}", battery.name);
        let gauge = create_gauge(&battery_title, battery.capacity as u16, battery_color);
        frame.render_widget(gauge, top_chunks[0]);

        // Basic info
        let basic_info = vec![
            Line::from(vec![
                Span::styled("状态: ", Style::default().fg(Color::Cyan)),
                Span::raw(match battery.status {
                    crate::power::battery::BatteryStatus::Charging => "充电中",
                    crate::power::battery::BatteryStatus::Discharging => "放电中",
                    crate::power::battery::BatteryStatus::Full => "已满",
                    crate::power::battery::BatteryStatus::NotCharging => "未充电",
                    crate::power::battery::BatteryStatus::Unknown => "未知",
                }),
            ]),
            Line::from(vec![
                Span::styled("容量级别: ", Style::default().fg(Color::Cyan)),
                Span::raw(&battery.capacity_level),
            ]),
            Line::from(vec![
                Span::styled("制造商: ", Style::default().fg(Color::Cyan)),
                Span::raw(battery.manufacturer.as_deref().unwrap_or("未知")),
            ]),
            Line::from(vec![
                Span::styled("型号: ", Style::default().fg(Color::Cyan)),
                Span::raw(battery.model_name.as_deref().unwrap_or("未知")),
            ]),
            Line::from(vec![
                Span::styled("技术类型: ", Style::default().fg(Color::Cyan)),
                Span::raw(battery.technology.as_deref().unwrap_or("未知")),
            ]),
        ];

        let basic_info_widget = create_info_block("基本信息", basic_info);
        frame.render_widget(basic_info_widget, top_chunks[1]);

        // Detailed info
        let mut detailed_items = Vec::new();

        if let Some(energy_now) = battery.energy_now {
            let (energy_val, energy_unit) = format_bytes(energy_now);
            detailed_items.push(create_formatted_list_item(
                "当前能量",
                format!("{:.2} {}Wh", energy_val, energy_unit),
                None,
            ));
        }

        if let Some(energy_full) = battery.energy_full {
            let (energy_val, energy_unit) = format_bytes(energy_full);
            detailed_items.push(create_formatted_list_item(
                "满充能量",
                format!("{:.2} {}Wh", energy_val, energy_unit),
                None,
            ));
        }

        if let Some(energy_design) = battery.energy_full_design {
            let (energy_val, energy_unit) = format_bytes(energy_design);
            detailed_items.push(create_formatted_list_item(
                "设计能量",
                format!("{:.2} {}Wh", energy_val, energy_unit),
                None,
            ));
        }

        if let Some(power_now) = battery.power_now {
            let (power_val, power_unit) = format_power(power_now);
            detailed_items.push(create_formatted_list_item(
                "当前功率",
                format!("{:.2} {}", power_val, power_unit),
                None,
            ));
        }

        if let Some(voltage_now) = battery.voltage_now {
            let (voltage_val, voltage_unit) = format_voltage(voltage_now);
            detailed_items.push(create_formatted_list_item(
                "当前电压",
                format!("{:.2} {}", voltage_val, voltage_unit),
                None,
            ));
        }

        if let Some(voltage_design) = battery.voltage_min_design {
            let (voltage_val, voltage_unit) = format_voltage(voltage_design);
            detailed_items.push(create_formatted_list_item(
                "设计电压",
                format!("{:.2} {}", voltage_val, voltage_unit),
                None,
            ));
        }

        if let Some(cycle_count) = battery.cycle_count {
            detailed_items.push(create_formatted_list_item(
                "循环次数",
                cycle_count.to_string(),
                Some("次"),
            ));
        }

        if let Some(health) = battery.health_percentage {
            detailed_items.push(create_formatted_list_item(
                "健康度",
                format!("{:.1}", health),
                Some("%"),
            ));
        }

        if let Some(ref time) = battery.time_to_empty {
            detailed_items.push(create_formatted_list_item("剩余时间", time.clone(), None));
        }

        if let Some(ref time) = battery.time_to_full {
            detailed_items.push(create_formatted_list_item("充满时间", time.clone(), None));
        }

        if let Some(ref serial) = battery.serial_number {
            detailed_items.push(create_formatted_list_item("序列号", serial.clone(), None));
        }

        let detailed_list = List::new(detailed_items)
            .block(Block::default().borders(Borders::ALL).title("详细信息"));

        frame.render_widget(detailed_list, chunks[1]);
    } else {
        let no_battery = Paragraph::new("未检测到电池")
            .block(Block::default().borders(Borders::ALL).title("电池信息"))
            .style(Style::default().fg(Color::Gray));
        frame.render_widget(no_battery, area);
    }
}

pub fn render_cpu(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8), // Summary
            Constraint::Min(0),    // Core details
        ])
        .split(area);

    // Summary section
    let summary_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30), // CPU usage
            Constraint::Percentage(70), // CPU info
        ])
        .split(chunks[0]);

    // CPU usage gauge
    let cpu_usage = power_info.cpu.total_usage.unwrap_or(0.0) as u16;
    let usage_color = if cpu_usage > 80 {
        Color::Red
    } else if cpu_usage > 50 {
        Color::Yellow
    } else {
        Color::Green
    };
    let usage_gauge = create_gauge("总体使用率", cpu_usage, usage_color);
    frame.render_widget(usage_gauge, summary_chunks[0]);

    // CPU summary info
    let avg_freq = if !power_info.cpu.cores.is_empty() {
        let total_freq: u64 = power_info.cpu.cores.iter().map(|c| c.current_freq).sum();
        total_freq / power_info.cpu.cores.len() as u64
    } else {
        0
    };

    let (freq_val, freq_unit) = format_frequency(avg_freq);

    let summary_info = vec![
        Line::from(vec![
            Span::styled("驱动: ", Style::default().fg(Color::Cyan)),
            Span::raw(&power_info.cpu.scaling_driver),
        ]),
        Line::from(vec![
            Span::styled("调频策略: ", Style::default().fg(Color::Cyan)),
            Span::raw(&power_info.cpu.current_governor),
        ]),
        Line::from(vec![
            Span::styled("平均频率: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{:.2} {}", freq_val, freq_unit)),
        ]),
        Line::from(vec![
            Span::styled("能效偏好: ", Style::default().fg(Color::Cyan)),
            Span::raw(
                power_info
                    .cpu
                    .energy_preference
                    .as_deref()
                    .unwrap_or("未设置"),
            ),
        ]),
        Line::from(vec![
            Span::styled("Boost: ", Style::default().fg(Color::Cyan)),
            Span::raw(match power_info.cpu.boost_enabled {
                Some(true) => "已启用",
                Some(false) => "已禁用",
                None => "未知",
            }),
        ]),
    ];

    let summary_widget = create_info_block("处理器概览", summary_info);
    frame.render_widget(summary_widget, summary_chunks[1]);

    // Core details
    let mut core_items = Vec::new();

    for core in &power_info.cpu.cores {
        let (freq_val, freq_unit) = format_frequency(core.current_freq);
        let (min_freq_val, min_freq_unit) = format_frequency(core.min_freq);
        let (max_freq_val, max_freq_unit) = format_frequency(core.max_freq);

        let usage_str = if let Some(usage) = core.usage {
            format!("{:.1}%", usage)
        } else {
            "N/A".to_string()
        };

        let core_info = format!(
            "核心{}: {:.2}{} ({:.1}{}-{:.1}{}) 使用率:{}",
            core.core_id,
            freq_val,
            freq_unit,
            min_freq_val,
            min_freq_unit,
            max_freq_val,
            max_freq_unit,
            usage_str
        );
        core_items.push(create_simple_list_item(core_info));

        if let Some(highest_perf) = core.amd_pstate_highest_perf {
            core_items.push(create_simple_list_item(format!(
                "    AMD最高性能: {}",
                highest_perf
            )));
        }

        if let Some(lowest_freq) = core.amd_pstate_lowest_nonlinear_freq {
            let (freq_val, freq_unit) = format_frequency(lowest_freq);
            core_items.push(create_simple_list_item(format!(
                "    AMD最低非线性频率: {:.2} {}",
                freq_val, freq_unit
            )));
        }
    }

    let core_list =
        List::new(core_items).block(Block::default().borders(Borders::ALL).title("核心详情"));

    frame.render_widget(core_list, chunks[1]);
}

pub fn render_thermal(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6), // Summary
            Constraint::Min(0),    // Zone details
        ])
        .split(area);

    // Thermal summary
    let mut summary_items = Vec::new();

    summary_items.push(ListItem::new(Line::from(vec![
        Span::styled("温度传感器: ", Style::default().fg(Color::Cyan)),
        Span::raw(power_info.thermal.zones.len().to_string()),
    ])));

    summary_items.push(ListItem::new(Line::from(vec![
        Span::styled("冷却设备: ", Style::default().fg(Color::Cyan)),
        Span::raw(power_info.thermal.cooling_devices.len().to_string()),
    ])));

    if let Some(cpu_temp) = power_info.thermal.cpu_temp {
        let temp_color = get_temperature_color(cpu_temp);
        summary_items.push(ListItem::new(Line::from(vec![
            Span::styled("CPU温度: ", Style::default().fg(Color::Cyan)),
            Span::styled(
                format!("{:.1}°C", cpu_temp),
                Style::default().fg(temp_color),
            ),
        ])));
    }

    if let Some(gpu_temp) = power_info.thermal.gpu_temp {
        let temp_color = get_temperature_color(gpu_temp);
        summary_items.push(ListItem::new(Line::from(vec![
            Span::styled("GPU温度: ", Style::default().fg(Color::Cyan)),
            Span::styled(
                format!("{:.1}°C", gpu_temp),
                Style::default().fg(temp_color),
            ),
        ])));
    }

    if let Some(max_temp) = power_info.thermal.get_max_temperature() {
        let temp_color = get_temperature_color(max_temp);
        summary_items.push(ListItem::new(Line::from(vec![
            Span::styled("最高温度: ", Style::default().fg(Color::Cyan)),
            Span::styled(
                format!("{:.1}°C", max_temp),
                Style::default().fg(temp_color),
            ),
        ])));
    }

    let summary_list =
        List::new(summary_items).block(Block::default().borders(Borders::ALL).title("温度概览"));

    frame.render_widget(summary_list, chunks[0]);

    // Zone details
    let mut zone_items = Vec::new();

    for zone in &power_info.thermal.zones {
        let temp_str = if let Some(temp) = zone.temperature {
            format!("{:.1}°C", temp)
        } else {
            "N/A".to_string()
        };

        zone_items.push(create_simple_list_item(format!(
            "{}: {}",
            zone.zone_type, temp_str
        )));

        if let Some(critical) = zone.critical_temp {
            zone_items.push(create_simple_list_item(format!(
                "  临界温度: {:.1}°C",
                critical
            )));
        }

        if let Some(hot) = zone.hot_temp {
            zone_items.push(create_simple_list_item(format!("  过热温度: {:.1}°C", hot)));
        }

        for trip in &zone.trip_points {
            if let Some(temp) = trip.temperature {
                zone_items.push(create_simple_list_item(format!(
                    "  {}: {:.1}°C",
                    trip.trip_type, temp
                )));
            }
        }
    }

    let zone_list =
        List::new(zone_items).block(Block::default().borders(Borders::ALL).title("温度区域详情"));

    frame.render_widget(zone_list, chunks[1]);
}

pub fn render_adapter(frame: &mut Frame, area: Rect, power_info: &PowerInfo) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6), // Summary
            Constraint::Min(0),    // Adapter details
        ])
        .split(area);

    // Power summary
    let mut summary_items = Vec::new();

    summary_items.push(ListItem::new(Line::from(vec![
        Span::styled("AC电源: ", Style::default().fg(Color::Cyan)),
        Span::styled(
            if power_info.adapter.ac_connected {
                "已连接"
            } else {
                "未连接"
            },
            if power_info.adapter.ac_connected {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Red)
            },
        ),
    ])));

    summary_items.push(ListItem::new(Line::from(vec![
        Span::styled("电源适配器: ", Style::default().fg(Color::Cyan)),
        Span::raw(power_info.adapter.adapters.len().to_string()),
    ])));

    summary_items.push(ListItem::new(Line::from(vec![
        Span::styled("活跃适配器: ", Style::default().fg(Color::Cyan)),
        Span::raw(
            power_info
                .adapter
                .get_connected_adapters()
                .len()
                .to_string(),
        ),
    ])));

    if let Some(total_power) = power_info.adapter.get_total_power() {
        let (power_val, power_unit) = format_power(total_power);
        summary_items.push(ListItem::new(Line::from(vec![
            Span::styled("总功率: ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{:.1} {}", power_val, power_unit)),
        ])));
    }

    if power_info.adapter.is_fast_charging() {
        summary_items.push(ListItem::new(Line::from(vec![
            Span::styled("快速充电: ", Style::default().fg(Color::Cyan)),
            Span::styled("是", Style::default().fg(Color::Green)),
        ])));
    }

    let summary_list =
        List::new(summary_items).block(Block::default().borders(Borders::ALL).title("电源概览"));

    frame.render_widget(summary_list, chunks[0]);

    // Adapter details
    let mut adapter_items = Vec::new();

    for adapter in &power_info.adapter.adapters {
        let status_text = if adapter.online { "在线" } else { "离线" };
        adapter_items.push(create_simple_list_item(format!(
            "{} ({}): {}",
            adapter.name, adapter.adapter_type, status_text
        )));

        if adapter.online {
            if let Some(voltage) = adapter.voltage_now {
                let (voltage_val, voltage_unit) = format_voltage(voltage);
                adapter_items.push(create_simple_list_item(format!(
                    "  电压: {:.2} {}",
                    voltage_val, voltage_unit
                )));
            }

            if let Some(current) = adapter.current_now {
                let current_a = current as f64 / 1_000_000.0;
                adapter_items.push(create_simple_list_item(format!(
                    "  电流: {:.2} A",
                    current_a
                )));
            }

            if let Some(power) = adapter.power_now {
                let (power_val, power_unit) = format_power(power);
                adapter_items.push(create_simple_list_item(format!(
                    "  功率: {:.1} {}",
                    power_val, power_unit
                )));
            }

            if let Some(ref usb_type) = adapter.usb_type {
                adapter_items.push(create_simple_list_item(format!("  USB类型: {}", usb_type)));
            }
        }
    }

    let adapter_list =
        List::new(adapter_items).block(Block::default().borders(Borders::ALL).title("适配器详情"));

    frame.render_widget(adapter_list, chunks[1]);
}
