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
    let mut hit_areas = Vec::new();

    let inner_width = area.width.saturating_sub(2);
    let mut render_line_counter: u16 = 0; // 实际渲染行计数

    let last_assistant_idx = session.messages.iter().rposition(|m| m.role == "assistant");

    for (idx, msg) in session.messages.iter().enumerate() {
        if msg.role == "tool" {
            if let Some(block_idx) = msg.terminal_index {
                if let Some(block) = state.terminal_blocks.get(block_idx) {
                    let title = format!("$ {} ", block.command);

                    // 只有有输出时才显示展开控制，并且记录标题行用于点击
                    if block.output.trim().is_empty() {
                        // 无输出：只显示命令，不显示展开/收起，不记录点击区域
                        lines.push(Line::from(vec![
                            Span::styled("▶ ", Style::default().fg(Color::Cyan)),
                            Span::styled(title, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                        ]));
                        render_line_counter += line_render_height(&lines[lines.len()-1], inner_width);
                    } else {
                        let suffix = if block.expanded { " [收起]" } else { " [展开]" };
                        let title_line_index = render_line_counter;
                        lines.push(Line::from(vec![
                            Span::styled("▶ ", Style::default().fg(Color::Cyan)),
                            Span::styled(title, Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                            Span::styled(suffix, Style::default().fg(Color::DarkGray)),
                        ]));
                        render_line_counter += line_render_height(&lines[lines.len()-1], inner_width);
                        hit_areas.push((title_line_index, block_idx));

                        if block.expanded {
                            for out_line in block.output.lines() {
                                lines.push(Line::from(vec![
                                    Span::styled(out_line.to_string(), Style::default().fg(Color::White)),
                                ]));
                                render_line_counter += line_render_height(&lines[lines.len()-1], inner_width);
                            }
                        }
                    }
                    // 添加空行
                    lines.push(Line::from(""));
                    render_line_counter += 1;
                    continue;
                }
            }
            continue;
        }

        let (prefix, color) = match msg.role.as_str() {
            "user" => ("You: ", Color::Green),
            "assistant" => ("AI: ", Color::Yellow),
            _ => ("System: ", Color::Magenta),
        };

        if state.thinking_mode && !state.think_content.is_empty() && Some(idx) == last_assistant_idx {
            lines.push(Line::from(vec![
                Span::styled("💭 Thinking: ", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            ]));
            render_line_counter += line_render_height(&lines[lines.len()-1], inner_width);
            for think_line in state.think_content.lines() {
                lines.push(Line::from(vec![
                    Span::styled(think_line.to_string(), Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC)),
                ]));
                render_line_counter += line_render_height(&lines[lines.len()-1], inner_width);
            }
            lines.push(Line::from(""));
            render_line_counter += 1;
        }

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
            render_line_counter += line_render_height(&lines[lines.len()-1], inner_width);
        }
        lines.push(Line::from(""));
        render_line_counter += 1;
    }

    state.terminal_hit_areas = hit_areas.clone();

    let content_height = render_line_counter;
    let visible_height = area.height.saturating_sub(2);
    let max_scroll = if content_height > visible_height {
        content_height - visible_height
    } else {
        0
    };

    state.max_scroll = max_scroll;

    // 自动滚动时使用 max_scroll
    let scroll = if state.auto_scroll {
        (max_scroll, 0)
    } else {
        (state.scroll_offset, 0)
    };

    let paragraph = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title("Chat"))
        .wrap(Wrap { trim: false })
        .scroll(scroll);

    f.render_widget(paragraph, area);
}

// 计算一个 Line 在给定宽度下占据的渲染行数（至少 1）
fn line_render_height(line: &Line, width: u16) -> u16 {
    if width == 0 {
        return 1;
    }
    let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    let text_width = text.width() as u16;
    if text_width == 0 {
        return 1;
    }
    let wrapped_lines = (text_width + width - 1) / width;
    wrapped_lines.max(1)
}
