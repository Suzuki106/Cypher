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

    // 构建状态文本
    let status_text = if state.streaming {
        "AI 正在输入...".to_string()
    } else if let Some(err) = &state.status.last_error {
        err.clone()
    } else {
        state.status.message.clone()
    };

    // 思考模式提示
    let think_status = if state.thinking_mode { " [Thinking ON]" } else { "" };

    let text = format!("{} | {}{}", tokens, status_text, think_status);
    let paragraph = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title("Status"))
        .style(Style::default().fg(Color::White));

    f.render_widget(paragraph, area);
}
