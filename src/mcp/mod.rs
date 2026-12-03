pub mod schema;
pub mod client;

pub use client::McpClient;

use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;
use schema::{Mcp, McpSchema};

#[derive(Debug)]
pub struct McpManager {
    pub mcps: Vec<Mcp>,
    pub mcps_dir: PathBuf,
}

impl McpManager {
    pub fn new() -> Result<Self> {
        let mcps_dir = dirs::config_dir()
            .context("No config directory found")?
            .join("cypher")
            .join("mcps");
        fs::create_dir_all(&mcps_dir)?;
        let mut manager = Self {
            mcps: Vec::new(),
            mcps_dir,
        };
        manager.load_mcps()?;
        Ok(manager)
    }

    pub fn load_mcps(&mut self) -> Result<()> {
        self.mcps.clear();
        if let Ok(entries) = fs::read_dir(&self.mcps_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let mcp_json = path.join("mcp.json");
                    if mcp_json.exists() {
                        if let Ok(content) = fs::read_to_string(&mcp_json) {
                            if let Ok(schema) = serde_json::from_str::<McpSchema>(&content) {
                                let mcp = Mcp { schema, path };
                                self.mcps.push(mcp);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn list_mcp_names(&self) -> Vec<String> {
        self.mcps.iter().map(|m| m.schema.name.clone()).collect()
    }

    pub fn get_mcp_content(&self, name: &str) -> Option<String> {
        self.mcps
            .iter()
            .find(|m| m.schema.name == name)
            .map(|m| {
                let mut result = String::new();
                if let Ok(schema_content) = std::fs::read_to_string(m.path.join("mcp.json")) {
                    result.push_str(&schema_content);
                    result.push_str("\n\n");
                }
                result
            })
    }
}
