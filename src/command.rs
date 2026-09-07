use crate::state::AppState;

pub fn execute(state: &mut AppState, input: &str) {
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.is_empty() {
        return;
    }

    match parts[0] {
        "/help" => {
            state.current_session_mut().messages.push(crate::api::types::Message {
                role: "system".to_string(),
                content: help_text().to_string(),
            });
        }
        "/new" => {
            state.create_new_session();
        }
        "/clear" => {
            state.current_session_mut().messages.clear();
        }
        "/model" => {
            if let Some(model) = parts.get(1) {
                state.config.model = model.to_string();
            }
        }
        "/save" => {
            if let Some(path) = parts.get(1) {
                let session = state.current_session();
                let json = serde_json::to_string_pretty(&session.messages)
                    .unwrap_or_default();
                std::fs::write(path, json).ok();
            }
        }
        "/rollback" => {
            state.open_rollback_selector();
        }
        "/session" => {
            state.open_session_selector();
        }
        "/think" => {
            state.thinking_mode = !state.thinking_mode;
            if state.thinking_mode {
                state.current_session_mut().messages.push(crate::api::types::Message {
                    role: "system".to_string(),
                    content: "思考模式已开启".to_string(),
                });
            } else {
                state.current_session_mut().messages.push(crate::api::types::Message {
                    role: "system".to_string(),
                    content: "思考模式已关闭".to_string(),
                });
            }
        }
        _ => {
            state.current_session_mut().messages.push(crate::api::types::Message {
                role: "system".to_string(),
                content: format!("Unknown command: {}", parts[0]),
            });
        }
    }
}

fn help_text() -> &'static str {
    r#"
可用命令:
/help          显示帮助
/new           创建新会话
/clear         清空当前聊天
/model <name>  设置模型
/save <path>   保存当前会话到JSON文件
/session       打开会话选择器
/rollback      打开回退选择器
/think         切换思考模式（显示AI思考过程）
"#
}
