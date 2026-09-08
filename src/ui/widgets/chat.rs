use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::state::AppState;

pub fn draw(f: &mut Frame, state: &mut AppState, area: Rect) {
    let session = state.current_session();
    let mut lines = Vec::new();

    // 找到最后一条 assistant 消息的索引（如果有）
    let last_assistant_idx = session.messages.iter().rposition(|m| m.role == "assistant");

    // 遍历所有消息，按行拆分显示
    for (idx, msg) in session.messages.iter().enumerate() {
        let (prefix, color) = match msg.role.as_str() {
            "user" => ("You: ", Color::Green),
            "assistant" => ("AI: ", Color::Yellow),
            _ => ("System: ", Color::Magenta),
        };

        // 如果是最后一条 assistant 且思考模式开启且有思考内容，则先插入思考块
        if state.thinking_mode && !state.think_content.is_empty() && Some(idx) == last_assistant_idx {
            lines.push(Line::from(vec![
                Span::styled("💭 Thinking: ", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            ]));
            for think_line in state.think_content.lines() {
                lines.push(Line::from(vec![
                    Span::styled(think_line.to_string(), Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
                ]));
            }
            lines.push(Line::from("")); // 空行分隔
        }

        // 将消息内容按行拆分，每行作为一个单独的 Line
        let content_lines: Vec<&str> = msg.content.lines().collect();
        for (i, line_content) in content_lines.iter().enumerate() {
            if i == 0 {
                lines.push(Line::from(vec![
                    Span::styled(prefix, Style::default().fg(color).add_modifier(Modifier::BOLD)),
                    Span::raw(line_content.to_string()),
                ]));
            } else {
                lines.push(Line::from(vec![
                    Span::raw(line_content.to_string()),
                ]));
            }
        }
        // 消息之间空行
        lines.push(Line::from(""));
    }

    // 计算渲染行数（考虑换行）
    let inner_width = area.width.saturating_sub(2); // 去掉左右边框
    let content_height = calc_content_height(&lines, inner_width) as u16;
    // 可视高度 = area.height 减去上下边框（各1）
    let visible_height = area.height.saturating_sub(2);
    let max_scroll = if content_height > visible_height {
        content_height - visible_height
    } else {
        0
    };

    // 更新状态中的最大滚动偏移（供鼠标滚动使用）
    state.max_scroll = max_scroll;

    // 滚动偏移：自动滚动时直接使用 max_scroll 滚到底部，手动滚动时限制在 max_scroll 范围内
    let scroll = if state.auto_scroll {
        (max_scroll, 0)
    } else {
        (state.scroll_offset.min(max_scroll), 0)
    };

    // 创建 Paragraph 并应用滚动
    let paragraph = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title("Chat"))
        .wrap(Wrap { trim: false })
        .scroll(scroll);

    f.render_widget(paragraph, area);
}

// 计算一组 Line 在给定宽度下渲染所需的总行数（近似）
fn calc_content_height(lines: &[Line], width: u16) -> usize {
    let mut total = 0;
    for line in lines {
        // 提取该 Line 的完整文本（拼接所有 Span 的内容）
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        let text_width = text.width() as u16; // 使用 unicode-width 计算显示宽度
        if text_width == 0 {
            total += 1; // 空行算一行
        } else {
            // 估算换行后的行数
            let wrapped_lines = (text_width as usize + width as usize - 1) / width as usize;
            total += wrapped_lines.max(1);
        }
    }
    total
}
