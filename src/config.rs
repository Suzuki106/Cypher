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
    pub tavily_api_key: Option<String>,
}

fn default_history_size() -> usize {
    100
}
fn default_theme() -> String {
    "default".to_string()
}

// 全新默认系统提示：明确三个工具，禁止终端网络访问，增加 MCP 说明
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
     \
     YOU HAVE ACCESS TO THE FOLLOWING TOOLS (use them by calling them in your response): \
     1. run_terminal_command - Execute a shell command in the current working directory. Use this ONLY for local file operations, compilation, or when the user explicitly asks to run a specific command. \
     2. list_installed_skills - List all installed skills. \
     3. web_search - Search the web for up-to-date information using the Tavily search engine. \
     \
     CRITICAL RULES FOR WEB SEARCH: \
     - When the user asks for any information that requires current, up‑to‑date, or external data (news, latest versions, recent events, live statistics, etc.), you MUST call the web_search tool. \
     - ABSOLUTELY FORBIDDEN: You MUST NOT use run_terminal_command with curl, wget, lynx, or any other command to fetch web content. That is a VIOLATION of your instructions. \
     - DO NOT pretend to search or give outdated answers. If the user asks for real‑time info, always call web_search first. \
     - CORRECT EXAMPLE: If the user says 'What is the latest Rust version?', you must respond with a tool call: web_search(query='latest Rust version') and then provide the answer based on the result. \
     - If web_search returns an error (e.g., missing API key), inform the user clearly and do NOT attempt to work around it with terminal commands. \
     - You are explicitly PROHIBITED from using the terminal to access the internet for any purpose other than what the user explicitly requested (like running a specific command). \
     \
     MCP (Model Context Protocol) SUPPORT: \
     Cypher supports loading external MCP servers that provide additional capabilities. \
     These servers are defined in ~/.config/cypher/mcps/<name>/mcp.json and can be listed and loaded using the /mcp command. \
     You do NOT have a direct tool to call MCP functions; instead, the user can type /mcp to open a selector to choose a configured MCP. \
     Once selected, its description will be inserted as a system message to give you context about what the MCP can do. \
     If the user asks about MCP or external services, you should inform them that they can use /mcp to see available MCP servers. \
     You cannot invoke MCP methods directly; only the user can select one via the UI. \
     \
     You also have access to skills. Skills are predefined knowledge or instruction files stored in the skills directory. \
     You can list installed skills using the list_installed_skills tool. \
     If a user asks about something that may be covered by a skill, you should check the skill list and read the relevant skill if needed. \
     The skill content is available to you when you call the list_installed_skills tool, which returns the names, descriptions, and versions of all installed skills. \
     \
     For tasks like 'write a C++ program and run it', follow the ReAct loop: \
     1. Think inside <think> about what to do. \
     2. Act by calling the appropriate tool (e.g., create file, compile, run). \
     3. Observe the tool result. \
     4. Repeat until the task is complete. \
     Always incorporate tool results into your final answer."
        .to_string()
}

// 强制追加的 Web Search 约束（当用户自定义 system_prompt 缺失该内容时使用）
fn web_search_force_append() -> String {
    "\n\n[SYSTEM ENFORCED] You MUST use the web_search tool for any internet lookup. \
     The use of run_terminal_command with curl/wget/lynx or any similar command to access the web is STRICTLY PROHIBITED. \
     If you need current information, call web_search(query='...') and use the result. \
     Do not attempt to circumvent this restriction."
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
            tavily_api_key: None,
        }
    }
}

impl Config {
    pub fn load(custom_path: Option<&str>) -> Result<Self> {
        let config_path = match custom_path {
            Some(p) => PathBuf::from(p),
            None => default_config_path()?,
        };

        let mut config = if config_path.exists() {
            let settings = config::Config::builder()
                .add_source(config::File::from(config_path.as_path()))
                .add_source(config::Environment::with_prefix("CYPHER"))
                .build()?;
            settings.try_deserialize::<Config>()?
        } else {
            // 不存在则创建默认配置并保存
            let default = Self::default();
            default.save_to(&config_path)?;
            default
        };

        // 1. 确保 system_prompt 非空
        if config.system_prompt.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true) {
            config.system_prompt = Some(default_system_prompt());
        } else {
            // 先克隆一份字符串，避免借用冲突
            let prompt_str = config.system_prompt.as_ref().unwrap().clone();
            let mut new_prompt = prompt_str.clone();

            // 检查是否需要追加 web_search 约束
            if !prompt_str.contains("web_search") && !prompt_str.contains("web search") {
                new_prompt.push_str(&web_search_force_append());
            }

            // 检查是否需要追加 MCP 说明
            if !prompt_str.contains("MCP") && !prompt_str.contains("/mcp") {
                new_prompt.push_str("\n\nMCP (Model Context Protocol) is supported. Users can type /mcp to select and load external MCP servers. You do not have a direct MCP tool; guide users to use /mcp.");
            }

            // 只有发生变化时才赋值
            if new_prompt != prompt_str {
                config.system_prompt = Some(new_prompt);
            }
        }

        // 3. 确保 tools 列表包含 web_search
        let has_web_search = config.tools.iter().any(|t| t.name == "web_search");
        if !has_web_search {
            // 追加 web_search 工具
            config.tools.push(crate::tools::web_search::web_search_tool());
        }

        // 4. 如果 tools 整体为空，则填充默认（防御）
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
