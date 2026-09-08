use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

use crate::state::AppState;
use crate::state_machine::AgentState;

/// 根据状态返回对应的颜色
fn state_color(state: &AgentState) -> Color {
    match state {
        AgentState::Idle => Color::Green,
        AgentState::Loading => Color::Yellow,
        AgentState::Generating => Color::Cyan,
        AgentState::WaitingForTool => Color::Blue,
        AgentState::Interrupted => Color::LightRed,
        AgentState::Error => Color::Red,
    }
}

/// 根据状态返回图标（简单的文本符号）
fn state_icon(state: &AgentState) -> &'static str {
    match state {
        AgentState::Idle => "●",
        AgentState::Loading => "⏳",
        AgentState::Generating => "▶",
        AgentState::WaitingForTool => "🔄",
        AgentState::Interrupted => "⏸",
        AgentState::Error => "✖",
    }
}

pub fn draw(f: &mut Frame, state: &mut AppState, area: Rect) {
    let session = state.current_session();
    let tokens = format!(
        "Tokens: {} (P:{} C:{})",
        session.token_usage.total_tokens,
        session.token_usage.prompt_tokens,
        session.token_usage.completion_tokens
    );

    // 日志：输出状态对象信息
    tracing::debug!(
        "[STATUS] area={:?} agent_state={:?} status_message={:?} status_last_error={:?} tokens={}",
        area,
        state.agent_state,
        state.status.message,
        state.status.last_error,
        tokens
    );

    // 状态标签
    let agent_state = state.agent_state.clone();
    let state_label = agent_state.label();
    let color = state_color(&agent_state);
    let icon = state_icon(&agent_state);

    // 如果 status.message 有具体信息（如错误），则优先显示
    let status_text = if let Some(err) = &state.status.last_error {
        err.clone()
    } else if !state.status.message.is_empty() {
        state.status.message.clone()
    } else {
        state_label
    };

    // 思考模式提示
    let think_status = if state.thinking_mode { " [Thinking ON]" } else { "" };

    // 组装第一行：状态图标 + 状态文字 + token 统计
    let line1 = Line::from(vec![
        Span::styled(icon, Style::default().fg(color).add_modifier(Modifier::BOLD)),
        Span::raw(" "),
        Span::styled(status_text, Style::default().fg(color).add_modifier(Modifier::BOLD)),
        Span::raw(" | "),
        Span::raw(tokens),
        Span::raw(think_status),
    ]);

    // 日志：输出实际渲染的文本
    tracing::debug!(
        "[STATUS] rendering text = {:?}",
        line1.spans.iter().map(|s| s.content.clone()).collect::<Vec<_>>()
    );

    let paragraph = Paragraph::new(line1)
        .block(Block::default().borders(Borders::ALL).title("Status"))
        .style(Style::default().fg(Color::White));

    f.render_widget(paragraph, area);
}
