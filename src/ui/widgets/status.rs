use ratatui::{
    layout::Rect,
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

use crate::state::AppState;

pub fn draw(f: &mut Frame, state: &mut AppState, area: Rect) {
    let session = state.current_session();
    let tokens = format!(
        "Tokens: {} (P:{} C:{})",
        session.token_usage.total_tokens,
        session.token_usage.prompt_tokens,
        session.token_usage.completion_tokens
    );
    let status = if state.streaming {
        "Streaming..."
    } else if let Some(err) = &state.status.last_error {
        &err[..err.len().min(50)]
    } else {
        &state.status.message
    };

    // 添加思考模式状态
    let think_status = if state.thinking_mode { " [Thinking ON]" } else { "" };

    let text = format!("{} | {}{}", tokens, status, think_status);
    let paragraph = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title("Status"))
        .style(Style::default().fg(Color::White));

    f.render_widget(paragraph, area);
}
