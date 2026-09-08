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

    // 使用状态机的状态标签
    let state_label = state.agent_state.label();

    // 如果 status.message 有具体信息，优先显示
    let status_text = if !state.status.message.is_empty() {
        state.status.message.clone()
    } else {
        state_label
    };

    let think_status = if state.thinking_mode { " [Thinking ON]" } else { "" };

    let text = format!("{} | {}{}", tokens, status_text, think_status);
    let paragraph = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title("Status"))
        .style(Style::default().fg(Color::White));

    f.render_widget(paragraph, area);
}
