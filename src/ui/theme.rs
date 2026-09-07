use ratatui::style::{Color, Style};

pub struct Theme {
    pub header_bg: Color,
    pub header_fg: Color,
    pub user_color: Color,
    pub assistant_color: Color,
    pub system_color: Color,
    pub input_bg: Color,
    pub input_fg: Color,
    pub status_bg: Color,
    pub status_fg: Color,
    pub border_style: Style,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            header_bg: Color::Cyan,
            header_fg: Color::Black,
            user_color: Color::Green,
            assistant_color: Color::Yellow,
            system_color: Color::Magenta,
            input_bg: Color::DarkGray,
            input_fg: Color::White,
            status_bg: Color::Blue,
            status_fg: Color::White,
            border_style: Style::default().fg(Color::DarkGray),
        }
    }
}
