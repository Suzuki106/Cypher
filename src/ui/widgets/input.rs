use ratatui::{
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::state::AppState;

pub fn draw(f: &mut Frame, state: &mut AppState, area: Rect) {
    let input = state.input.buffer.clone();
    let prompt = "> ";

    let mut valid_commands = vec![
        "/help".to_string(),
        "/new".to_string(),
        "/clear".to_string(),
        "/model".to_string(),
        "/save".to_string(),
        "/rollback".to_string(),
        "/session".to_string(),
        "/skill".to_string(),
        "/mcp".to_string(),
    ];

    for skill in &state.skill_manager.skills {
        valid_commands.push(format!("/{}", skill.schema.name));
    }

    for mcp in &state.mcp_manager.mcps {
        valid_commands.push(format!("/{}", mcp.schema.name));
    }

    let (command_str, command_style, rest_str) = if input.starts_with('!') {
        (input.clone(), Style::default().fg(Color::Green), String::new())
    } else if input.starts_with('/') {
        let first_word_end = input.find(char::is_whitespace).unwrap_or(input.len());
        let first_word = &input[..first_word_end];
        let is_valid = valid_commands.contains(&first_word.to_string());
        let style = if is_valid {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Red)
        };
        let cmd = first_word.to_string();
        let rest = if first_word_end < input.len() {
            input[first_word_end..].to_string()
        } else {
            String::new()
        };
        (cmd, style, rest)
    } else {
        (input.clone(), Style::default().fg(Color::White), String::new())
    };

    let mut spans = vec![
        Span::styled(prompt, Style::default().fg(Color::White)),
        Span::styled(command_str, command_style),
    ];
    if !rest_str.is_empty() {
        spans.push(Span::styled(rest_str, Style::default().fg(Color::White)));
    }
    let line = Line::from(spans);

    let paragraph = Paragraph::new(line)
        .block(Block::default().borders(Borders::ALL).title("Input"))
        .style(Style::default().fg(Color::White));

    f.render_widget(paragraph, area);

    let prompt_width = prompt.width() as u16;
    let cursor_byte_index = state
        .input
        .buffer
        .char_indices()
        .nth(state.input.cursor)
        .map(|(i, _)| i)
        .unwrap_or(state.input.buffer.len());
    let prefix = &state.input.buffer[..cursor_byte_index];
    let prefix_width = prefix.width() as u16;

    let cursor_x = area.x + 1 + prompt_width + prefix_width;
    f.set_cursor(cursor_x, area.y + 1);
}
