use ratatui::{
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

use crate::state::AppState;

pub fn draw(f: &mut Frame, state: &mut AppState, area: Rect) {
    if let (Some(cmd), Some(output)) = (&state.terminal_cmd, &state.terminal_output) {
        let mut lines = vec![
            Line::from(vec![
                Span::styled("$ ", Style::default().fg(Color::Green)),
                Span::styled(cmd.clone(), Style::default().fg(Color::White)),
            ])
        ];

        // 将输出按行拆分并添加颜色
        for line in output.lines() {
            lines.push(Line::from(Span::styled(line.to_string(), Style::default().fg(Color::Cyan))));
        }

        let paragraph = Paragraph::new(lines)
            .block(Block::default().borders(Borders::ALL).title("Terminal Output"))
            .wrap(Wrap { trim: false });

        f.render_widget(paragraph, area);
    }
}
