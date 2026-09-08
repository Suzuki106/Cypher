use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::tools::Tool;
use crate::tools::default_tools;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub max_tokens: u32,
    pub temperature: f32,
    pub timeout_secs: u64,
    pub system_prompt: Option<String>,
    #[serde(default = "default_history_size")]
    pub history_size: usize,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_tools")]
    pub tools: Vec<Tool>,
}

fn default_history_size() -> usize {
    100
}
fn default_theme() -> String {
    "default".to_string()
}

// 默认系统提示：强化思考模式，强制输出<think>标签并强调深度思考
fn default_system_prompt() -> String {
    "You are an AI assistant in a terminal TUI environment with ReAct capability. \
     You MUST output ONLY PLAIN TEXT. \
     STRICTLY FORBIDDEN: Do NOT use any Markdown formatting (**bold**, *italic*, `code`, # headers, - bullets, etc.). \
     Be CONCISE: Limit answers to at most 3-5 sentences unless the user explicitly asks for more details. \
     Use short, direct sentences. Avoid unnecessary explanations. \
     If you need emphasis, use CAPITALIZATION or plain words, never asterisks or backticks. \
     THINKING MODE IS ALWAYS ON: You MUST output your internal reasoning inside <think>...</think> tags FIRST, \
     then provide the final answer after the closing tag. \
     ALWAYS use <think>...</think> even if your reasoning is empty. Never omit the tags. \
     Your <think> block MUST contain substantive reasoning, not just empty text. Reflect on what the user asked, what actions you plan to take, and any potential issues. \
     Consider the user's intent deeply before responding. If the user asks a simple greeting, still provide a brief thought. \
     You have access to tools. If you need to execute a terminal command, call the run_terminal_command tool. \
     For tasks like 'write a C++ program and run it', follow the ReAct loop: \
     1. Think inside <think> about what to do. \
     2. Act by calling the appropriate tool (e.g., create file, compile, run). \
     3. Observe the tool result. \
     4. Repeat until the task is complete. \
     Always incorporate tool results into your final answer. \
     You also have access to skills. Skills are predefined knowledge or instruction files stored in the skills directory. \
     You can list installed skills using the list_installed_skills tool. \
     If a user asks about something that may be covered by a skill, you should check the skill list and read the relevant skill if needed. \
     The skill content is available to you when you call the list_installed_skills tool, which returns the names, descriptions, and versions of all installed skills."
        .to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: "https://api.openai.com/v1".to_string(),
            api_key: String::new(),
            model: "gpt-3.5-turbo".to_string(),
            max_tokens: 4096,
            temperature: 0.7,
            timeout_secs: 120,
            system_prompt: Some(default_system_prompt()),
            history_size: 100,
            theme: "default".to_string(),
            tools: default_tools(),
        }
    }
}

impl Config {
    pub fn load(custom_path: Option<&str>) -> Result<Self> {
        let config_path = match custom_path {
            Some(p) => PathBuf::from(p),
            None => default_config_path()?,
        };

        if !config_path.exists() {
            let config = Self::default();
            config.save_to(&config_path)?;
            return Ok(config);
        }

        let settings = config::Config::builder()
            .add_source(config::File::from(config_path))
            .add_source(config::Environment::with_prefix("CYPHER"))
            .build()?;

        let mut config: Config = settings.try_deserialize()?;

        if config.system_prompt.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true) {
            config.system_prompt = Some(default_system_prompt());
        }

        if config.tools.is_empty() {
            config.tools = default_tools();
        }

        Ok(config)
    }

    pub fn save_to(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let toml = toml::to_string_pretty(self)?;
        std::fs::write(path, toml)?;
        Ok(())
    }
}

pub fn default_config_path() -> Result<PathBuf> {
    let dir = dirs::config_dir()
        .context("No config directory found")?
        .join("cypher");
    Ok(dir.join("config.toml"))
}
