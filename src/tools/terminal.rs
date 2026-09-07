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
