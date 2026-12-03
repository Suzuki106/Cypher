use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::mem::discriminant;

use crate::state::AppState;

/// 帧门控:保存上一帧(前缓冲)的渲染签名,决定这一帧要不要重建。
///
/// ratatui 的 `Terminal` 内部已经维护前后两个 `Buffer`,并在 flush 时逐 cell diff,
/// 只把变化的 cell 写出去。这里补的是它的上游:内容没变时连 Buffer 都不重建 ——
/// 否则每帧仍要为全部历史消息重新分配 `Line`/`String`,末尾还会无条件写一遍光标转义序列。
#[derive(Default)]
pub struct FrameGate {
    last_signature: Option<u64>,
    last_size: (u16, u16),
}

impl FrameGate {
    /// 签名或终端尺寸发生变化时返回 `true`,并提交当前帧作为新的前缓冲。
    pub fn should_draw(&mut self, state: &AppState, size: (u16, u16)) -> bool {
        let signature = signature(state);
        if self.last_signature == Some(signature) && self.last_size == size {
            return false;
        }
        self.last_signature = Some(signature);
        self.last_size = size;
        true
    }
}

/// 把 `ui::draw` 读取到的全部输入折叠成一个 u64。
///
/// 必须覆盖每一个会影响画面的字段:漏掉一个,那个字段变化时画面就不会刷新。
/// 反过来,渲染过程中被写回的字段(`max_scroll`、`terminal_hit_areas`)必须排除,
/// 否则每帧都会因为自触发而重绘。
pub fn signature(state: &AppState) -> u64 {
    let mut hasher = DefaultHasher::new();

    state.current_session.hash(&mut hasher);
    state.sessions.len().hash(&mut hasher);
    for session in &state.sessions {
        session.name.hash(&mut hasher);
    }

    let session = state.current_session();
    session.token_usage.total_tokens.hash(&mut hasher);
    session.token_usage.prompt_tokens.hash(&mut hasher);
    session.token_usage.completion_tokens.hash(&mut hasher);
    for message in &session.messages {
        message.role.hash(&mut hasher);
        message.content.hash(&mut hasher);
        message.terminal_index.hash(&mut hasher);
    }

    for block in &state.terminal_blocks {
        block.command.hash(&mut hasher);
        block.output.hash(&mut hasher);
        block.expanded.hash(&mut hasher);
    }

    // 输入框的命令高亮依赖这两组名字,即使选择器没打开也要算
    for skill in &state.skill_manager.skills {
        skill.schema.name.hash(&mut hasher);
        skill.schema.version.hash(&mut hasher);
    }
    for mcp in &state.mcp_manager.mcps {
        mcp.schema.name.hash(&mut hasher);
        mcp.schema.version.hash(&mut hasher);
    }

    state.input.buffer.hash(&mut hasher);
    state.input.cursor.hash(&mut hasher);
    state.scroll_offset.hash(&mut hasher);
    state.auto_scroll.hash(&mut hasher);
    state.thinking_mode.hash(&mut hasher);

    state.show_session_selector.hash(&mut hasher);
    state.session_selector_selected.hash(&mut hasher);
    state.show_rollback_selector.hash(&mut hasher);
    state.rollback_selected.hash(&mut hasher);
    state.show_skill_selector.hash(&mut hasher);
    state.skill_selector_selected.hash(&mut hasher);
    state.show_mcp_selector.hash(&mut hasher);
    state.mcp_selector_selected.hash(&mut hasher);

    state.status.message.hash(&mut hasher);
    state.status.last_error.hash(&mut hasher);
    discriminant(&state.agent_state).hash(&mut hasher);

    hasher.finish()
}
