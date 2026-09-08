use serde_json::json;
use crate::tools::Tool;

pub fn list_skills_tool() -> Tool {
    Tool::new(
        "list_installed_skills",
        "List all installed skills available to the AI agent, including their names, descriptions, and versions.",
        json!({
            "type": "object",
            "properties": {},
            "required": []
        })
    )
}