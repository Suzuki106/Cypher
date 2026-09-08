use ratatui::layout::{Constraint, Direction, Layout, Rect};

pub fn main_layout(area: Rect) -> Vec<Rect> {
    Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(3),   // chat
            Constraint::Length(3), // input
            Constraint::Length(3), // status（原为2，高度不足导致内容被边框裁剪）
        ])
        .split(area)
        .to_vec()
}
