mod power;
mod ui;

use anyhow::Result;
use clap::Parser;
use tokio::time::{Duration, sleep};

use ui::{app::App, events::handle_events, restore_terminal, setup_terminal};

#[derive(Parser)]
#[command(name = "power-monitor")]
#[command(about = "一个TUI电源监控应用")]
#[command(version = "0.1.0")]
struct Args {
    /// 更新间隔（秒）
    #[arg(short, long, default_value = "2")]
    interval: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let mut terminal = setup_terminal()?;
    let mut app = App::new();
    app.update_interval = Duration::from_secs(args.interval);

    // 初始数据加载
    if let Err(e) = app.update_power_info().await {
        eprintln!("初始化失败: {}", e);
        restore_terminal()?;
        return Err(e);
    }

    let result = run_app(&mut terminal, &mut app).await;

    // 清理终端
    restore_terminal()?;

    match result {
        Ok(_) => println!("程序正常退出"),
        Err(e) => {
            eprintln!("程序异常退出: {}", e);
            std::process::exit(1);
        }
    }

    Ok(())
}

async fn run_app(terminal: &mut ui::AppTerminal, app: &mut App) -> Result<()> {
    loop {
        terminal.draw(|frame| app.render(frame))?;

        if let Some(key_event) = handle_events().await? {
            app.handle_key_event(key_event).await?;

            if app.should_quit {
                break;
            }
        }

        if app.should_update() {
            app.update_power_info().await?;
        }

        sleep(Duration::from_millis(50)).await;
    }

    Ok(())
}
