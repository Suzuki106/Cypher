use crate::state::AppState;

pub fn execute(state: &mut AppState, input: &str) {
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.is_empty() {
        return;
    }

    let cmd = parts[0];

    match cmd {
        "/help" => {
            state.current_session_mut().messages.push(crate::api::types::Message::new("system", help_text()));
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
        "/skill" => {
            // 像对话一样，由 System 输出 skills 列表
            let skill_list = state.skill_manager.skills.clone();
            let mut content = String::from("已安装的技能列表:\n");
            for (i, skill) in skill_list.iter().enumerate() {
                content.push_str(&format!("{}. {} (v{}) - {}\n", i + 1, skill.schema.name, skill.schema.version, skill.schema.description));
            }
            if content == "已安装的技能列表:\n" {
                content = "当前没有安装任何技能。".to_string();
            }
            let msg = crate::api::types::Message::new("system", &content);
            state.current_session_mut().messages.push(msg);
            state.auto_scroll = true;
            let _ = state.save_current_session();
        }
        // 其他以 `/` 开头的输入（例如技能指令）将不在此处理，由 app.rs 判定为普通用户消息
        _ => {
            // 未知内置指令，仅提示错误，不处理技能（技能在 app.rs 中拦截）
            let msg = crate::api::types::Message::new("system", &format!("Unknown command: {}", cmd));
            state.current_session_mut().messages.push(msg);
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
/skill         由系统输出已安装技能列表
/技能名        作为普通消息发送（AI 将自动读取技能内容并响应，例如 /interview 帮我做一场面试）
"#
}
