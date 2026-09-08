use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillSchema {
    pub name: String,
    pub description: String,
    pub version: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub entry_point: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Skill {
    pub schema: SkillSchema,
    pub path: PathBuf,
}

impl Skill {
    pub fn get_content(&self) -> String {
        let mut result = String::new();
        if let Ok(schema_content) = std::fs::read_to_string(self.path.join("skill.json")) {
            result.push_str(&schema_content);
            result.push_str("\n\n");
        }
        if let Ok(desc_content) = std::fs::read_to_string(self.path.join("SKILL.md")) {
            result.push_str(&desc_content);
        }
        result
    }
}