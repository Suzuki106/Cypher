use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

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
}

fn default_history_size() -> usize {
    100
}
fn default_theme() -> String {
    "default".to_string()
}

// 严格禁止 markdown，要求简洁，强制思考模式输出 think 标签
fn default_system_prompt() -> String {
    "You are an AI assistant in a terminal TUI environment. \
     You MUST output ONLY PLAIN TEXT. \
     STRICTLY FORBIDDEN: Do NOT use any Markdown formatting (**bold**, *italic*, `code`, # headers, - bullets, etc.). \
     Be CONCISE: Limit answers to at most 3-5 sentences unless the user explicitly asks for more details. \
     Use short, direct sentences. Avoid unnecessary explanations. \
     If you need emphasis, use CAPITALIZATION or plain words, never asterisks or backticks. \
     When thinking mode is enabled, you MUST output your internal reasoning inside <think>...</think> tags FIRST, \
     then provide the final answer after the closing tag. \
     ALWAYS use <think>...</think> even if your reasoning is empty. Never omit the tags."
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
            .add_source(config::Environment::with_prefix("AGENT_TUI"))
            .build()?;

        let mut config: Config = settings.try_deserialize()?;

        // 如果配置文件中没有 system_prompt 或为空，则强制使用默认严格提示词
        if config.system_prompt.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true) {
            config.system_prompt = Some(default_system_prompt());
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
        .join("agent_tui");
    Ok(dir.join("config.toml"))
}
