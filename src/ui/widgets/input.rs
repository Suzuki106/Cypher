use ratatui::{
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::state::AppState;

// 定义有效指令列表（用于高亮判断）
const VALID_COMMANDS: &[&str] = &[
    "/help", "/new", "/clear", "/model", "/save", "/rollback", "/session", "/think",
];

pub fn draw(f: &mut Frame, state: &mut AppState, area: Rect) {
    let input = state.input.buffer.clone();
    let prompt = "> ";

    // 根据输入内容决定颜色
    let (input_style, _) = if input.starts_with('!') {
        // 终端命令：绿色高亮
        (Style::default().fg(Color::Green), false)
    } else if input.starts_with('/') {
        let first_word = input.split_whitespace().next().unwrap_or("");
        if VALID_COMMANDS.contains(&first_word) {
            // 有效指令：青色高亮
            (Style::default().fg(Color::Cyan), false)
        } else {
            // 无效指令：红色高亮
            (Style::default().fg(Color::Red), false)
        }
    } else {
        (Style::default().fg(Color::White), false)
    };

    let line = Line::from(vec![
        Span::styled(prompt, Style::default().fg(Color::White)),
        Span::styled(input, input_style),
    ]);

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
