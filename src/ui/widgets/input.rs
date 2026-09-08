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

    // 动态构建有效指令列表：包含所有内置命令，同时加入所有已安装的技能名
    let mut valid_commands = vec![
        "/help".to_string(),
        "/new".to_string(),
        "/clear".to_string(),
        "/model".to_string(),
        "/save".to_string(),
        "/rollback".to_string(),
        "/session".to_string(),
        "/skill".to_string(),
    ];

    // 将技能名注册为合法指令
    for skill in &state.skill_manager.skills {
        valid_commands.push(format!("/{}", skill.schema.name));
    }

    // 初始样式
    let mut command_style = Style::default().fg(Color::White); // 指令本身的样式
    let mut command_str = String::new();
    let mut rest_str = String::new();

    if input.starts_with('!') {
        // 终端命令：绿色高亮（整个指令字符串）
        command_style = Style::default().fg(Color::Green);
        command_str = input.clone();
    } else if input.starts_with('/') {
        // 找到第一个空格位置（或字符串末尾）
        let first_word_end = input.find(char::is_whitespace).unwrap_or(input.len());
        let first_word = &input[..first_word_end];
        let is_valid = valid_commands.contains(&first_word.to_string());
        
        // 指令本身的颜色
        command_style = if is_valid {
            Style::default().fg(Color::Cyan)
        } else {
            Style::default().fg(Color::Red)
        };
        
        command_str = first_word.to_string();
        
        // 提取指令后面的参数，参数保持普通白色样式
        if first_word_end < input.len() {
            rest_str = input[first_word_end..].to_string();
        }
    } else {
        // 普通输入
        command_str = input.clone();
        command_style = Style::default().fg(Color::White);
    }

    // 构建行内容：Prompt + 指令（高亮） + 参数（普通颜色）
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

    // 光标位置计算（基于原始输入的字节索引）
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
