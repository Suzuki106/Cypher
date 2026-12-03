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
        .mcp_manager
        .mcps
        .iter()
        .enumerate()
        .map(|(i, mcp)| {
            let label = format!("{}: {} (v{})", i, mcp.schema.name, mcp.schema.version);
            let style = if i == state.mcp_selector_selected {
                Style::default().fg(Color::Black).bg(Color::Magenta).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(Line::from(vec![Span::styled(label, style)]))
        })
        .collect();

    let block = Block::default()
        .borders(Borders::ALL)
        .title("MCPs")
        .style(Style::default().bg(Color::DarkGray));

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().bg(Color::Magenta));

    f.render_stateful_widget(list, area, &mut ratatui::widgets::ListState::default().with_selected(Some(state.mcp_selector_selected)));
}
