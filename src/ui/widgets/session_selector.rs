use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem},
    Frame,
};

use crate::state::AppState;

pub fn draw(f: &mut Frame, state: &mut AppState, area: Rect) {
    let items: Vec<ListItem> = state
        .sessions
        .iter()
        .enumerate()
        .map(|(i, session)| {
            let label = format!("{}: {}", i, session.name);
            let style = if i == state.session_selector_selected {
                Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(Line::from(vec![Span::styled(label, style)]))
        })
        .collect();

    // 设置块背景为深色，实心效果
    let block = Block::default()
        .borders(Borders::ALL)
        .title("Sessions")
        .style(Style::default().bg(Color::DarkGray));

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().bg(Color::Cyan));

    f.render_stateful_widget(list, area, &mut ratatui::widgets::ListState::default().with_selected(Some(state.session_selector_selected)));
}
