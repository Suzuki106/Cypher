use serde_json::json;
use crate::tools::Tool;

// 定义终端执行工具
pub fn terminal_tool() -> Tool {
    Tool::new(
        "run_terminal_command",
        "Execute a shell command in the current working directory and return its stdout/stderr.",
        json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "The shell command to execute (e.g., 'ls', 'cd ..', 'cat file.txt')."
                }
            },
            "required": ["command"]
        })
    )
}

// 新增：获取已安装的skill列表的工具
pub fn list_skills_tool() -> Tool {
    Tool::new(
        "list_skills",
        "List all installed skills in the agent_tui skills directory.",
        json!({
            "type": "object",
            "properties": {},
            "required": []
        })
    )
}

// 新增：读取指定skill内容的工具
pub fn read_skill_tool() -> Tool {
    Tool::new(
        "read_skill",
        "Read the content of a specific installed skill (skill.json and SKILL.md).",
        json!({
            "type": "object",
            "properties": {
                "skill_name": {
                    "type": "string",
                    "description": "The name of the skill to read."
                }
            },
            "required": ["skill_name"]
        })
    )
}
