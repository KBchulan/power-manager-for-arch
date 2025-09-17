use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
};
use std::time::Instant;

use crate::power::control::{CpuGovernor, EnergyPreference, PowerController, PowerMode};

#[derive(Debug, Clone)]
pub enum PowerControlMessage {
    Success(String),
    Error(String),
}

pub struct PowerControlUI {
    pub show_power_menu: bool,
    pub power_mode_state: ListState,
    pub custom_governor_state: ListState,
    pub custom_epp_state: ListState,
    pub show_custom_menu: bool,
    pub custom_boost_enabled: bool,
    pub message: Option<(PowerControlMessage, Instant)>,
    pub show_confirmation: bool,
    pub pending_action: Option<PendingAction>,
    pub custom_focus: CustomFocus,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CustomFocus {
    Governor,
    EnergyPreference,
    Boost,
}

#[derive(Debug, Clone)]
pub enum PendingAction {
    ApplyMode(PowerMode),
    ApplyCustom {
        governor: CpuGovernor,
        epp: EnergyPreference,
        boost: bool,
    },
}

impl Default for PowerControlUI {
    fn default() -> Self {
        let mut power_mode_state = ListState::default();
        power_mode_state.select(Some(1)); // 默认选择平衡模式

        let mut custom_governor_state = ListState::default();
        custom_governor_state.select(Some(0));

        let mut custom_epp_state = ListState::default();
        custom_epp_state.select(Some(2)); // 默认选择balance_performance

        Self {
            show_power_menu: false,
            power_mode_state,
            custom_governor_state,
            custom_epp_state,
            show_custom_menu: false,
            custom_boost_enabled: true,
            message: None,
            show_confirmation: false,
            pending_action: None,
            custom_focus: CustomFocus::Governor,
        }
    }
}

impl PowerControlUI {
    pub fn toggle_power_menu(&mut self) {
        self.show_power_menu = !self.show_power_menu;
        if !self.show_power_menu {
            self.show_custom_menu = false;
            self.show_confirmation = false;
            self.pending_action = None;
        }
    }

    pub fn next_power_mode(&mut self) {
        let modes = PowerController::get_all_power_modes();
        let i = match self.power_mode_state.selected() {
            Some(i) => (i + 1) % modes.len(),
            None => 0,
        };
        self.power_mode_state.select(Some(i));
    }

    pub fn previous_power_mode(&mut self) {
        let modes = PowerController::get_all_power_modes();
        let i = match self.power_mode_state.selected() {
            Some(i) => (i + modes.len() - 1) % modes.len(),
            None => 0,
        };
        self.power_mode_state.select(Some(i));
    }

    pub fn select_current_power_mode(&mut self) {
        if let Some(selected) = self.power_mode_state.selected() {
            let modes = PowerController::get_all_power_modes();
            if let Some(&mode) = modes.get(selected) {
                if mode == PowerMode::Custom {
                    self.show_custom_menu = true;
                } else {
                    self.pending_action = Some(PendingAction::ApplyMode(mode));
                    self.show_confirmation = true;
                }
            }
        }
    }

    pub fn handle_custom_menu(&mut self, key_code: crossterm::event::KeyCode) {
        use crossterm::event::KeyCode;

        match key_code {
            KeyCode::Tab => self.cycle_custom_focus(),
            KeyCode::Up => self.custom_menu_up(),
            KeyCode::Down => self.custom_menu_down(),
            KeyCode::Char(' ') => self.toggle_custom_boost(),
            KeyCode::Enter => self.apply_custom_config(),
            KeyCode::Esc => self.show_custom_menu = false,
            _ => {}
        }
    }

    fn cycle_custom_focus(&mut self) {
        self.custom_focus = match self.custom_focus {
            CustomFocus::Governor => CustomFocus::EnergyPreference,
            CustomFocus::EnergyPreference => CustomFocus::Boost,
            CustomFocus::Boost => CustomFocus::Governor,
        };
    }

    fn custom_menu_up(&mut self) {
        match self.custom_focus {
            CustomFocus::Governor => {
                let governors = PowerController::get_all_governors();
                let i = match self.custom_governor_state.selected() {
                    Some(i) => (i + governors.len() - 1) % governors.len(),
                    None => 0,
                };
                self.custom_governor_state.select(Some(i));
            }
            CustomFocus::EnergyPreference => {
                let epps = PowerController::get_all_energy_preferences();
                let i = match self.custom_epp_state.selected() {
                    Some(i) => (i + epps.len() - 1) % epps.len(),
                    None => 0,
                };
                self.custom_epp_state.select(Some(i));
            }
            CustomFocus::Boost => {
                // Boost只有开关，上下键相当于切换
                self.custom_boost_enabled = !self.custom_boost_enabled;
            }
        }
    }

    fn custom_menu_down(&mut self) {
        match self.custom_focus {
            CustomFocus::Governor => {
                let governors = PowerController::get_all_governors();
                let i = match self.custom_governor_state.selected() {
                    Some(i) => (i + 1) % governors.len(),
                    None => 0,
                };
                self.custom_governor_state.select(Some(i));
            }
            CustomFocus::EnergyPreference => {
                let epps = PowerController::get_all_energy_preferences();
                let i = match self.custom_epp_state.selected() {
                    Some(i) => (i + 1) % epps.len(),
                    None => 0,
                };
                self.custom_epp_state.select(Some(i));
            }
            CustomFocus::Boost => {
                // Boost只有开关，上下键相当于切换
                self.custom_boost_enabled = !self.custom_boost_enabled;
            }
        }
    }

    fn toggle_custom_boost(&mut self) {
        self.custom_boost_enabled = !self.custom_boost_enabled;
    }

    fn apply_custom_config(&mut self) {
        if let (Some(gov_idx), Some(epp_idx)) = (
            self.custom_governor_state.selected(),
            self.custom_epp_state.selected(),
        ) {
            let governors = PowerController::get_all_governors();
            let epps = PowerController::get_all_energy_preferences();

            if let (Some(&governor), Some(&epp)) = (governors.get(gov_idx), epps.get(epp_idx)) {
                self.pending_action = Some(PendingAction::ApplyCustom {
                    governor,
                    epp,
                    boost: self.custom_boost_enabled,
                });
                self.show_confirmation = true;
            }
        }
    }

    pub fn confirm_action(&mut self) -> Option<PendingAction> {
        self.show_confirmation = false;
        self.pending_action.take()
    }

    pub fn cancel_action(&mut self) {
        self.show_confirmation = false;
        self.pending_action = None;
    }

    pub fn set_message(&mut self, message: PowerControlMessage) {
        self.message = Some((message, Instant::now()));
    }

    pub fn clear_expired_message(&mut self) {
        if let Some((_, timestamp)) = &self.message {
            if timestamp.elapsed().as_secs() >= 3 {
                self.message = None;
            }
        }
    }

    pub fn render(&mut self, f: &mut Frame, area: Rect) {
        self.clear_expired_message();

        if self.show_power_menu {
            self.render_power_menu(f, area);
        }

        if let Some((ref message, _)) = self.message {
            self.render_message(f, area, message);
        }
    }

    fn render_power_menu(&mut self, f: &mut Frame, area: Rect) {
        let popup_area = self.centered_rect(80, 70, area);
        f.render_widget(Clear, popup_area);

        if self.show_confirmation {
            self.render_confirmation(f, popup_area);
        } else if self.show_custom_menu {
            self.render_custom_menu(f, popup_area);
        } else {
            self.render_mode_selection(f, popup_area);
        }
    }

    fn render_mode_selection(&mut self, f: &mut Frame, area: Rect) {
        let block = Block::default()
            .title("电源模式选择")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan));

        let inner = block.inner(area);
        f.render_widget(block, area);

        let modes = PowerController::get_all_power_modes();
        let items: Vec<ListItem> = modes
            .iter()
            .map(|mode| {
                let content = vec![Line::from(vec![
                    Span::styled(mode.display_name(), Style::default().fg(Color::Yellow)),
                    Span::raw(" - "),
                    Span::styled(mode.description(), Style::default().fg(Color::Gray)),
                ])];
                ListItem::new(content)
            })
            .collect();

        let list = List::new(items)
            .highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▶ ");

        f.render_stateful_widget(list, inner, &mut self.power_mode_state);

        // 底部帮助信息
        let help_area = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(3)])
            .split(area)[1];

        let help_text = Paragraph::new("↑↓: 选择  Enter: 确认  Esc: 取消")
            .style(Style::default().fg(Color::Gray))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::TOP));

        f.render_widget(help_text, help_area);
    }

    fn render_custom_menu(&mut self, f: &mut Frame, area: Rect) {
        let block = Block::default()
            .title("自定义电源配置")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Green));

        let inner = block.inner(area);
        f.render_widget(block, area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(7),
                Constraint::Length(3),
                Constraint::Min(0),
            ])
            .split(inner);

        // Governor选择
        let gov_focused = matches!(self.custom_focus, CustomFocus::Governor);
        let gov_block = Block::default()
            .title(if gov_focused {
                "► CPU调频策略 (Governor)"
            } else {
                "CPU调频策略 (Governor)"
            })
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if gov_focused {
                Color::Yellow
            } else {
                Color::White
            }));
        let gov_inner = gov_block.inner(chunks[0]);
        f.render_widget(gov_block, chunks[0]);

        let governors = PowerController::get_all_governors();
        let gov_items: Vec<ListItem> = governors
            .iter()
            .map(|gov| ListItem::new(gov.display_name()))
            .collect();

        let gov_list = List::new(gov_items)
            .highlight_style(
                Style::default()
                    .bg(if gov_focused {
                        Color::Yellow
                    } else {
                        Color::DarkGray
                    })
                    .fg(Color::Black),
            )
            .highlight_symbol("▶ ");

        f.render_stateful_widget(gov_list, gov_inner, &mut self.custom_governor_state);

        // EPP选择
        let epp_focused = matches!(self.custom_focus, CustomFocus::EnergyPreference);
        let epp_block = Block::default()
            .title(if epp_focused {
                "► 能效偏好 (Energy Performance Preference)"
            } else {
                "能效偏好 (Energy Performance Preference)"
            })
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if epp_focused {
                Color::Yellow
            } else {
                Color::White
            }));
        let epp_inner = epp_block.inner(chunks[1]);
        f.render_widget(epp_block, chunks[1]);

        let epps = PowerController::get_all_energy_preferences();
        let epp_items: Vec<ListItem> = epps
            .iter()
            .map(|epp| {
                ListItem::new(vec![Line::from(vec![
                    Span::styled(epp.display_name(), Style::default().fg(Color::Yellow)),
                    Span::raw(" - "),
                    Span::styled(epp.description(), Style::default().fg(Color::Gray)),
                ])])
            })
            .collect();

        let epp_list = List::new(epp_items)
            .highlight_style(
                Style::default()
                    .bg(if epp_focused {
                        Color::Yellow
                    } else {
                        Color::DarkGray
                    })
                    .fg(Color::Black),
            )
            .highlight_symbol("▶ ");

        f.render_stateful_widget(epp_list, epp_inner, &mut self.custom_epp_state);

        // Boost设置
        let boost_focused = matches!(self.custom_focus, CustomFocus::Boost);
        let boost_text = format!(
            "CPU Boost: {} (空格切换)",
            if self.custom_boost_enabled {
                "✅ 启用"
            } else {
                "❌ 禁用"
            }
        );
        let boost_paragraph = Paragraph::new(boost_text)
            .style(Style::default().fg(if self.custom_boost_enabled {
                Color::Green
            } else {
                Color::Red
            }))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(if boost_focused {
                        "► Boost设置"
                    } else {
                        "Boost设置"
                    })
                    .border_style(Style::default().fg(if boost_focused {
                        Color::Yellow
                    } else {
                        Color::White
                    })),
            );

        f.render_widget(boost_paragraph, chunks[2]);

        // 帮助信息
        let help_text = "Tab: 切换焦点  ↑↓: 选择  空格: 切换Boost  Enter: 应用配置  Esc: 返回";
        let help_paragraph = Paragraph::new(help_text)
            .style(Style::default().fg(Color::Gray))
            .alignment(Alignment::Center);

        f.render_widget(help_paragraph, chunks[3]);
    }

    fn render_confirmation(&self, f: &mut Frame, area: Rect) {
        let popup_area = self.centered_rect(60, 30, area);
        f.render_widget(Clear, popup_area);

        let block = Block::default()
            .title("⚠️ 确认操作")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));

        let inner = block.inner(popup_area);
        f.render_widget(block, popup_area);

        let text = match &self.pending_action {
            Some(PendingAction::ApplyMode(mode)) => {
                format!("确定要切换到 {} 吗？", mode.display_name())
            }
            Some(PendingAction::ApplyCustom {
                governor,
                epp,
                boost,
            }) => {
                format!(
                    "确定要应用自定义配置吗？\n\nGovernor: {}\nEPP: {}\nBoost: {}",
                    governor.display_name(),
                    epp.display_name(),
                    if *boost { "启用" } else { "禁用" }
                )
            }
            None => "确定要执行此操作吗？".to_string(),
        };

        let confirmation_text = Paragraph::new(text)
            .style(Style::default().fg(Color::White))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true });

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(2)])
            .split(inner);

        f.render_widget(confirmation_text, chunks[0]);

        let help_text = Paragraph::new("Enter: 确认  Esc: 取消")
            .style(Style::default().fg(Color::Gray))
            .alignment(Alignment::Center);

        f.render_widget(help_text, chunks[1]);
    }

    fn render_message(&self, f: &mut Frame, area: Rect, message: &PowerControlMessage) {
        let popup_area = self.centered_rect(50, 20, area);
        f.render_widget(Clear, popup_area);

        let (title, content, color) = match message {
            PowerControlMessage::Success(msg) => ("✅ 操作成功", msg.as_str(), Color::Green),
            PowerControlMessage::Error(msg) => ("❌ 操作失败", msg.as_str(), Color::Red),
        };

        let block = Block::default()
            .title(title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(color));

        let paragraph = Paragraph::new(content)
            .style(Style::default().fg(Color::White))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .block(block);

        f.render_widget(paragraph, popup_area);
    }

    fn centered_rect(&self, percent_x: u16, percent_y: u16, r: Rect) -> Rect {
        let popup_layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage((100 - percent_y) / 2),
                Constraint::Percentage(percent_y),
                Constraint::Percentage((100 - percent_y) / 2),
            ])
            .split(r);

        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage((100 - percent_x) / 2),
                Constraint::Percentage(percent_x),
                Constraint::Percentage((100 - percent_x) / 2),
            ])
            .split(popup_layout[1])[1]
    }
}
