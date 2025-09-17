use crate::power::PowerInfo;
use crate::power::control::{PowerConfig, PowerController};
use crate::ui::power_control::{PendingAction, PowerControlMessage, PowerControlUI};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Tabs},
};
use tokio::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TabIndex {
    Overview = 0,
    Battery = 1,
    CPU = 2,
    Thermal = 3,
    Adapter = 4,
}

impl TabIndex {
    pub fn next(self) -> Self {
        match self {
            TabIndex::Overview => TabIndex::Battery,
            TabIndex::Battery => TabIndex::CPU,
            TabIndex::CPU => TabIndex::Thermal,
            TabIndex::Thermal => TabIndex::Adapter,
            TabIndex::Adapter => TabIndex::Overview,
        }
    }

    pub fn previous(self) -> Self {
        match self {
            TabIndex::Overview => TabIndex::Adapter,
            TabIndex::Battery => TabIndex::Overview,
            TabIndex::CPU => TabIndex::Battery,
            TabIndex::Thermal => TabIndex::CPU,
            TabIndex::Adapter => TabIndex::Thermal,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            TabIndex::Overview => "总览",
            TabIndex::Battery => "电池",
            TabIndex::CPU => "处理器",
            TabIndex::Thermal => "温度",
            TabIndex::Adapter => "电源",
        }
    }
}

pub struct App {
    pub current_tab: TabIndex,
    pub power_info: Option<PowerInfo>,
    pub last_update: Instant,
    pub update_interval: Duration,
    pub should_quit: bool,
    pub error_message: Option<String>,
    pub power_control_ui: PowerControlUI,
    pub permissions_checked: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            current_tab: TabIndex::Overview,
            power_info: None,
            last_update: Instant::now(),
            update_interval: Duration::from_secs(2),
            should_quit: false,
            error_message: None,
            power_control_ui: PowerControlUI::default(),
            permissions_checked: false,
        }
    }

    pub async fn update_power_info(&mut self) -> Result<()> {
        match PowerInfo::collect_all().await {
            Ok(info) => {
                self.power_info = Some(info);
                self.error_message = None;
                self.last_update = Instant::now();
            }
            Err(e) => {
                self.error_message = Some(format!("获取电源信息失败: {}", e));
            }
        }
        Ok(())
    }

    pub fn should_update(&self) -> bool {
        self.last_update.elapsed() >= self.update_interval
    }

    pub async fn handle_key_event(&mut self, key: KeyEvent) -> Result<()> {
        // 如果电源控制菜单开启，优先处理电源控制按键
        if self.power_control_ui.show_power_menu {
            return self.handle_power_control_keys(key).await;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                self.should_quit = true;
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            KeyCode::Left | KeyCode::Char('h') => {
                self.current_tab = self.current_tab.previous();
            }
            KeyCode::Right | KeyCode::Char('l') => {
                self.current_tab = self.current_tab.next();
            }
            KeyCode::Char('r') => {
                // Force refresh
                self.last_update = Instant::now() - self.update_interval;
            }
            KeyCode::Char('p') => {
                // 打开电源控制菜单
                self.open_power_control_menu().await;
            }
            KeyCode::Tab => {
                self.current_tab = self.current_tab.next();
            }
            KeyCode::BackTab => {
                self.current_tab = self.current_tab.previous();
            }
            KeyCode::Char('1') => self.current_tab = TabIndex::Overview,
            KeyCode::Char('2') => self.current_tab = TabIndex::Battery,
            KeyCode::Char('3') => self.current_tab = TabIndex::CPU,
            KeyCode::Char('4') => self.current_tab = TabIndex::Thermal,
            KeyCode::Char('5') => self.current_tab = TabIndex::Adapter,
            _ => {}
        }
        Ok(())
    }

    async fn open_power_control_menu(&mut self) {
        // 首次打开时检查权限
        if !self.permissions_checked {
            match PowerController::check_permissions().await {
                Ok(()) => {
                    self.permissions_checked = true;
                    self.power_control_ui.toggle_power_menu();
                }
                Err(e) => {
                    self.power_control_ui
                        .set_message(PowerControlMessage::Error(e.to_string()));
                }
            }
        } else {
            self.power_control_ui.toggle_power_menu();
        }
    }

    async fn handle_power_control_keys(&mut self, key: KeyEvent) -> Result<()> {
        if self.power_control_ui.show_confirmation {
            match key.code {
                KeyCode::Enter => {
                    if let Some(action) = self.power_control_ui.confirm_action() {
                        self.execute_power_action(action).await;
                    }
                }
                KeyCode::Esc => {
                    self.power_control_ui.cancel_action();
                }
                _ => {}
            }
        } else if self.power_control_ui.show_custom_menu {
            self.power_control_ui.handle_custom_menu(key.code);
        } else {
            match key.code {
                KeyCode::Up => {
                    self.power_control_ui.previous_power_mode();
                }
                KeyCode::Down => {
                    self.power_control_ui.next_power_mode();
                }
                KeyCode::Enter => {
                    self.power_control_ui.select_current_power_mode();
                }
                KeyCode::Esc => {
                    self.power_control_ui.toggle_power_menu();
                }
                _ => {}
            }
        }
        Ok(())
    }

    async fn execute_power_action(&mut self, action: PendingAction) {
        let result = match action {
            PendingAction::ApplyMode(mode) => PowerController::apply_mode(mode).await,
            PendingAction::ApplyCustom {
                governor,
                epp,
                boost,
            } => {
                let config = PowerConfig::new(governor, epp, boost);
                PowerController::apply_config(&config).await
            }
        };

        match result {
            Ok(message) => {
                self.power_control_ui
                    .set_message(PowerControlMessage::Success(message));
                // 立即刷新电源信息以显示变化
                self.last_update = Instant::now() - self.update_interval;
            }
            Err(e) => {
                self.power_control_ui
                    .set_message(PowerControlMessage::Error(e.to_string()));
            }
        }

        // 关闭菜单
        self.power_control_ui.toggle_power_menu();
    }

    pub fn render(&mut self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Tabs
                Constraint::Min(0),    // Content
                Constraint::Length(1), // Status bar
            ])
            .split(frame.area());

        self.render_tabs(frame, chunks[0]);
        self.render_content(frame, chunks[1]);
        self.render_status_bar(frame, chunks[2]);

        // 渲染电源控制UI覆盖层
        self.power_control_ui.render(frame, frame.area());
    }

    fn render_tabs(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        let titles: Vec<_> = [
            TabIndex::Overview,
            TabIndex::Battery,
            TabIndex::CPU,
            TabIndex::Thermal,
            TabIndex::Adapter,
        ]
        .iter()
        .map(|t| Line::from(t.title()))
        .collect();

        let tabs = Tabs::new(titles)
            .block(Block::default().borders(Borders::ALL).title("电源监控"))
            .style(Style::default().fg(Color::White))
            .highlight_style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )
            .select(self.current_tab as usize);

        frame.render_widget(tabs, area);
    }

    fn render_content(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        if let Some(ref error) = self.error_message {
            let error_paragraph = Paragraph::new(error.as_str())
                .block(Block::default().borders(Borders::ALL).title("错误"))
                .style(Style::default().fg(Color::Red))
                .alignment(Alignment::Center);
            frame.render_widget(error_paragraph, area);
            return;
        }

        match self.power_info.as_ref() {
            Some(info) => match self.current_tab {
                TabIndex::Overview => crate::ui::tabs::render_overview(frame, area, info),
                TabIndex::Battery => crate::ui::tabs::render_battery(frame, area, info),
                TabIndex::CPU => crate::ui::tabs::render_cpu(frame, area, info),
                TabIndex::Thermal => crate::ui::tabs::render_thermal(frame, area, info),
                TabIndex::Adapter => crate::ui::tabs::render_adapter(frame, area, info),
            },
            None => {
                let loading_paragraph = Paragraph::new("加载中...")
                    .block(Block::default().borders(Borders::ALL).title("状态"))
                    .style(Style::default().fg(Color::Yellow))
                    .alignment(Alignment::Center);
                frame.render_widget(loading_paragraph, area);
            }
        }
    }

    fn render_status_bar(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        let status_text = vec![
            Span::raw("快捷键: "),
            Span::styled("q/Esc", Style::default().fg(Color::Yellow)),
            Span::raw(" 退出 | "),
            Span::styled("←→/hl", Style::default().fg(Color::Yellow)),
            Span::raw(" 切换标签 | "),
            Span::styled("r", Style::default().fg(Color::Yellow)),
            Span::raw(" 刷新 | "),
            Span::styled("p", Style::default().fg(Color::Cyan)),
            Span::raw(" 电源控制 | "),
            Span::styled("1-5", Style::default().fg(Color::Yellow)),
            Span::raw(" 快速切换"),
        ];

        let status_line = Line::from(status_text);
        let status_paragraph = Paragraph::new(status_line).style(Style::default().fg(Color::Gray));

        frame.render_widget(status_paragraph, area);
    }
}
