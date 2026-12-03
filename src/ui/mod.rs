pub mod frame;
pub mod layout;
pub mod theme;
pub mod widgets;

use ratatui::{Frame, widgets::Clear};
use ratatui::layout::Rect;

use crate::state::AppState;

pub fn draw(f: &mut Frame, state: &mut AppState) {
    let full_area = f.size();
    tracing::debug!("[UI] Drawing full area: {:?}", full_area);
    let chunks = layout::main_layout(full_area);
    let chat_area = chunks[0];
    let input_area = chunks[1];
    let status_area = chunks[2];

    widgets::chat::draw(f, state, chat_area);
    widgets::input::draw(f, state, input_area);
    widgets::status::draw(f, state, status_area);

    // 绘制会话选择器覆盖层
    if state.show_session_selector {
        tracing::debug!("[UI] Drawing session selector overlay");
        let area = Rect {
            x: full_area.width / 4,
            y: full_area.height / 4,
            width: full_area.width / 2,
            height: full_area.height / 2,
        };
        f.render_widget(Clear, area);
        widgets::session_selector::draw(f, state, area);
    }

    // 绘制回退选择器覆盖层
    if state.show_rollback_selector {
        tracing::debug!("[UI] Drawing rollback selector overlay");
        let area = Rect {
            x: full_area.width / 4,
            y: full_area.height / 4,
            width: full_area.width / 2,
            height: full_area.height / 2,
        };
        f.render_widget(Clear, area);
        widgets::rollback_selector::draw(f, state, area);
    }

    // 绘制技能选择器覆盖层
    if state.show_skill_selector {
        tracing::debug!("[UI] Drawing skill selector overlay");
        let area = Rect {
            x: full_area.width / 4,
            y: full_area.height / 4,
            width: full_area.width / 2,
            height: full_area.height / 2,
        };
        f.render_widget(Clear, area);
        widgets::skill_selector::draw(f, state, area);
    }

    // 绘制 MCP 选择器覆盖层
    if state.show_mcp_selector {
        tracing::debug!("[UI] Drawing MCP selector overlay");
        let area = Rect {
            x: full_area.width / 4,
            y: full_area.height / 4,
            width: full_area.width / 2,
            height: full_area.height / 2,
        };
        f.render_widget(Clear, area);
        widgets::mcp_selector::draw(f, state, area);
    }
}
