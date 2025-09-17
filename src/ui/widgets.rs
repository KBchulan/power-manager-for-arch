use ratatui::{
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Gauge, ListItem, Paragraph},
};

pub fn create_gauge(label: &str, percentage: u16, color: Color) -> Gauge<'_> {
    Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(label))
        .gauge_style(Style::default().fg(color))
        .percent(percentage)
        .label(format!("{}%", percentage))
}

pub fn create_info_block<'a>(title: &'a str, content: Vec<Line<'a>>) -> Paragraph<'a> {
    Paragraph::new(content)
        .block(Block::default().borders(Borders::ALL).title(title))
        .style(Style::default().fg(Color::White))
}

pub fn create_simple_list_item(text: String) -> ListItem<'static> {
    ListItem::new(Line::from(text))
}

pub fn create_formatted_list_item(
    label: &str,
    value: String,
    unit: Option<&str>,
) -> ListItem<'static> {
    let text = if let Some(unit) = unit {
        format!("{}: {} {}", label, value, unit)
    } else {
        format!("{}: {}", label, value)
    };
    ListItem::new(Line::from(text))
}

pub fn format_bytes(bytes: u64) -> (f64, &'static str) {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_index = 0;

    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }

    (size, UNITS[unit_index])
}

pub fn format_frequency(freq_khz: u64) -> (f64, &'static str) {
    if freq_khz >= 1_000_000 {
        (freq_khz as f64 / 1_000_000.0, "GHz")
    } else {
        (freq_khz as f64 / 1_000.0, "MHz")
    }
}

pub fn format_power(power_uw: u64) -> (f64, &'static str) {
    if power_uw >= 1_000_000 {
        (power_uw as f64 / 1_000_000.0, "W")
    } else {
        (power_uw as f64 / 1_000.0, "mW")
    }
}

pub fn format_voltage(voltage_uv: u64) -> (f64, &'static str) {
    (voltage_uv as f64 / 1_000_000.0, "V")
}

pub fn get_temperature_color(temp: f64) -> Color {
    if temp >= 80.0 {
        Color::Red
    } else if temp >= 60.0 {
        Color::Yellow
    } else {
        Color::Green
    }
}

pub fn get_battery_color(percentage: u8) -> Color {
    if percentage <= 15 {
        Color::Red
    } else if percentage <= 30 {
        Color::Yellow
    } else {
        Color::Green
    }
}
