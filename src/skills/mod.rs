pub mod schema;

use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;
use schema::{Skill, SkillSchema};

#[derive(Debug)]
pub struct SkillManager {
    pub skills: Vec<Skill>,
    pub skills_dir: PathBuf,
}

impl SkillManager {
    pub fn new() -> Result<Self> {
        let skills_dir = dirs::config_dir()
            .context("No config directory found")?
            .join("cypher") // 修改：原为 agent_tui
            .join("skills");
        fs::create_dir_all(&skills_dir)?;
        let mut manager = Self {
            skills: Vec::new(),
            skills_dir,
        };
        manager.load_skills()?;
        Ok(manager)
    }

    pub fn load_skills(&mut self) -> Result<()> {
        self.skills.clear();
        if let Ok(entries) = fs::read_dir(&self.skills_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let skill_json = path.join("skill.json");
                    if skill_json.exists() {
                        if let Ok(content) = fs::read_to_string(&skill_json) {
                            if let Ok(schema) = serde_json::from_str::<SkillSchema>(&content) {
                                let skill = Skill { schema, path };
                                self.skills.push(skill);
                            }
                        }
                    } else if path.join("SKILL.md").exists() {
                        // 如果没有 skill.json，但有 SKILL.md，则使用目录名构造 schema
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Unknown")
                            .to_string();
                        let schema = SkillSchema {
                            name,
                            description: "No skill.json found, using directory name.".to_string(),
                            version: "0.0.0".to_string(),
                            tags: vec![],
                            entry_point: "SKILL.md".to_string(),
                            capabilities: vec![],
                        };
                        self.skills.push(Skill { schema, path });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn list_skill_names(&self) -> Vec<String> {
        self.skills.iter().map(|s| s.schema.name.clone()).collect()
    }

    pub fn get_skill_content(&self, name: &str) -> Option<String> {
        self.skills
            .iter()
            .find(|s| s.schema.name == name)
            .map(|s| s.get_content())
    }
}
