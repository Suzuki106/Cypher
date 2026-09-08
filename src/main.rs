use std::io;
use std::panic;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::Parser;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use tokio::sync::Mutex;

mod app;
mod config;
mod event;
mod state;
mod state_machine;
mod command;
mod history;
mod utils;
mod api;
mod ui;
mod tools;
mod skills;

use crate::app::App;
use crate::config::Config;
use crate::event::EventHandler;
use crate::state::AppState;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to custom config file
    #[arg(short, long)]
    config: Option<String>,

    /// Verbose logging (debug level)
    #[arg(short, long)]
    verbose: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    panic::set_hook(Box::new(|panic_info| {
        disable_raw_mode().ok();
        execute!(io::stdout(), LeaveAlternateScreen).ok();
        eprintln!("Panic: {}", panic_info);
    }));

    let args = Args::parse();
    init_logging(args.verbose)?;

    let config = Config::load(args.config.as_deref())
        .context("Failed to load configuration")?;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let events = EventHandler::new(100); // 100ms tick 提升流畅度
    let state = Arc::new(Mutex::new(AppState::new(config)?));

    let res = App::new().run(&mut terminal, events, state).await;

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        eprintln!("Error: {:?}", err);
    }
    Ok(())
}

fn init_logging(verbose: bool) -> Result<()> {
    use tracing_subscriber::{fmt, prelude::*, EnvFilter};
    use std::fs;
    use chrono::Local;

    let filter = if verbose {
        EnvFilter::new("debug")
    } else {
        EnvFilter::new("info")
    };

    let log_dir = dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("cypher/logs"); // 修改：原为 agent_tui/logs
    // 确保目录存在，否则创建
    fs::create_dir_all(&log_dir)
        .with_context(|| format!("Failed to create log directory: {:?}", log_dir))?;

    let timestamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let file_name = format!("cypher-{}.log", timestamp); // 修改：原为 agent_tui-{}.log
    let file_appender = tracing_appender::rolling::never(&log_dir, &file_name);

    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::Layer::new().with_writer(file_appender).with_ansi(false))
        .init();

    Ok(())
}
