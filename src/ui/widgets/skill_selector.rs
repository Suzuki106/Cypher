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
        .skill_manager
        .skills
        .iter()
        .enumerate()
        .map(|(i, skill)| {
            let label = format!("{}: {} (v{})", i, skill.schema.name, skill.schema.version);
            let style = if i == state.skill_selector_selected {
                Style::default().fg(Color::Black).bg(Color::Green).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(Line::from(vec![Span::styled(label, style)]))
        })
        .collect();

    // 设置块背景为深色，实心效果
    let block = Block::default()
        .borders(Borders::ALL)
        .title("Skills")
        .style(Style::default().bg(Color::DarkGray));

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().bg(Color::Green));

    f.render_stateful_widget(list, area, &mut ratatui::widgets::ListState::default().with_selected(Some(state.skill_selector_selected)));
}