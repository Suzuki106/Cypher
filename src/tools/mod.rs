pub mod terminal;
pub mod skills;
pub mod web_search;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub parameters: Value, // JSON Schema
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

impl Tool {
    pub fn new(name: &str, description: &str, parameters: Value) -> Self {
        Self {
            name: name.to_string(),
            description: description.to_string(),
            parameters,
        }
    }
}

// 默认工具列表
pub fn default_tools() -> Vec<Tool> {
    vec![
        terminal::terminal_tool(),
        skills::list_skills_tool(),
        web_search::web_search_tool(),
    ]
}
