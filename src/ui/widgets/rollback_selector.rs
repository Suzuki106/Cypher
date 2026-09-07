use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem},
    Frame,
};

use crate::state::AppState;

pub fn draw(f: &mut Frame, state: &mut AppState, area: Rect) {
    let user_messages = state.current_user_messages();
    let items: Vec<ListItem> = user_messages
        .iter()
        .enumerate()
        .map(|(i, msg)| {
            // 截断消息内容，防止过长
            let content = if msg.content.chars().count() > 30 {
                let truncated: String = msg.content.chars().take(30).collect();
                format!("{}...", truncated)
            } else {
                msg.content.clone()
            };
            let label = format!("{}: {}", i, content);
            let style = if i == state.rollback_selected {
                Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(Line::from(vec![Span::styled(label, style)]))
        })
        .collect();

    let block = Block::default()
        .borders(Borders::ALL)
        .title("Rollback to user message")
        .style(Style::default().bg(Color::DarkGray));

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().bg(Color::Yellow));

    f.render_stateful_widget(list, area, &mut ratatui::widgets::ListState::default().with_selected(Some(state.rollback_selected)));
}
