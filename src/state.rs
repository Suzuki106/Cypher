use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Instant;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use uuid::Uuid;
use serde::{Serialize, Deserialize};
use tokio::sync::{mpsc, Mutex};
use serde_json::Value;
use tokio::process::Command as TokioCommand;
use tokio::fs;

use crate::api::types::Message;
use crate::config::Config;
use crate::event::Event;
use crate::skills::SkillManager;
use crate::mcp::McpManager;
use crate::mcp::client::McpClient;
use crate::state_machine::AgentState;

#[derive(Debug, Clone)]
pub struct TerminalBlock {
    pub command: String,
    pub output: String,
    pub expanded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub name: String,
    pub messages: Vec<Message>,
    pub created_at: DateTime<Local>,
    pub updated_at: DateTime<Local>,
    pub token_usage: TokenUsage,
    pub title_generated: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
}

#[derive(Debug)]
pub struct AppState {
    pub config: Config,
    pub sessions: VecDeque<Session>,
    pub current_session: usize,
    pub input: InputState,
    pub status: StatusState,
    pub scroll_offset: u16,
    pub last_tick: Instant,
    pub streaming: bool,
    pub session_dir: PathBuf,
    pub show_session_selector: bool,
    pub session_selector_selected: usize,
    pub show_rollback_selector: bool,
    pub rollback_selected: usize,
    pub show_skill_selector: bool,
    pub skill_selector_selected: usize,
    pub show_mcp_selector: bool,
    pub mcp_selector_selected: usize,
    pub thinking_mode: bool,
    pub think_content: String,
    pub auto_scroll: bool,
    pub max_scroll: u16,
    pub cwd: PathBuf,
    pub skill_manager: SkillManager,
    pub mcp_manager: McpManager,
    pub mcp_clients: HashMap<String, Arc<Mutex<McpClient>>>,
    pub terminal_blocks: Vec<TerminalBlock>,
    pub terminal_hit_areas: Vec<(u16, u16, usize)>,
    pub cancel_request: Arc<AtomicBool>,
    pub last_ctrl_c: Option<Instant>,
    pub agent_state: AgentState,
}

#[derive(Debug)]
pub struct InputState {
    pub buffer: String,
    pub cursor: usize,
    pub history: Vec<String>,
    pub history_index: Option<usize>,
}

impl InputState {
    pub fn new() -> Self {
        Self {
            buffer: String::new(),
            cursor: 0,
            history: Vec::new(),
            history_index: None,
        }
    }

    pub fn handle_key(&mut self, key: crossterm::event::KeyEvent) -> bool {
        if key.kind != crossterm::event::KeyEventKind::Press {
            return false;
        }
        match key.code {
            crossterm::event::KeyCode::Char(c) => {
                let byte_index = self.buffer.char_indices().nth(self.cursor).map(|(i, _)| i).unwrap_or(self.buffer.len());
                self.buffer.insert(byte_index, c);
                self.cursor += 1;
                true
            }
            crossterm::event::KeyCode::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    let byte_index = self.buffer.char_indices().nth(self.cursor).map(|(i, _)| i).unwrap();
                    self.buffer.remove(byte_index);
                }
                true
            }
            crossterm::event::KeyCode::Delete => {
                if self.cursor < self.buffer.chars().count() {
                    let byte_index = self.buffer.char_indices().nth(self.cursor).map(|(i, _)| i).unwrap();
                    self.buffer.remove(byte_index);
                }
                true
            }
            crossterm::event::KeyCode::Left => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                }
                true
            }
            crossterm::event::KeyCode::Right => {
                if self.cursor < self.buffer.chars().count() {
                    self.cursor += 1;
                }
                true
            }
            crossterm::event::KeyCode::Home => {
                self.cursor = 0;
                true
            }
            crossterm::event::KeyCode::End => {
                self.cursor = self.buffer.chars().count();
                true
            }
            _ => false,
        }
    }

    pub fn take(&mut self) -> String {
        let s = std::mem::take(&mut self.buffer);
        self.cursor = 0;
        s
    }
}

#[derive(Debug)]
pub struct StatusState {
    pub connected: bool,
    pub message: String,
    pub api_latency_ms: Option<u64>,
    pub last_error: Option<String>,
}

impl AppState {
    pub fn new(config: Config) -> Result<Self> {
        let session_dir = dirs::config_dir()
            .context("No config directory found")?
            .join("cypher")
            .join("sessions");
        std::fs::create_dir_all(&session_dir)?;

        let mut sessions = VecDeque::new();
        if let Ok(entries) = std::fs::read_dir(&session_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map(|e| e == "json").unwrap_or(false) {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        if let Ok(session) = serde_json::from_str::<Session>(&content) {
                            sessions.push_back(session);
                        }
                    }
                }
            }
        }

        let new_session = Session {
            id: Uuid::new_v4(),
            name: "New Chat".to_string(),
            messages: Vec::new(),
            created_at: Local::now(),
            updated_at: Local::now(),
            token_usage: TokenUsage::default(),
            title_generated: false,
        };
        sessions.push_back(new_session);
        let current_session = sessions.len() - 1;

        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

        let skill_manager = SkillManager::new()?;
        let mcp_manager = McpManager::new()?;

        Ok(Self {
            config,
            sessions,
            current_session,
            input: InputState::new(),
            status: StatusState {
                connected: false,
                message: "初始化中...".to_string(),
                api_latency_ms: None,
                last_error: None,
            },
            scroll_offset: 0,
            last_tick: Instant::now(),
            streaming: false,
            session_dir,
            show_session_selector: false,
            session_selector_selected: current_session,
            show_rollback_selector: false,
            rollback_selected: 0,
            show_skill_selector: false,
            skill_selector_selected: 0,
            show_mcp_selector: false,
            mcp_selector_selected: 0,
            thinking_mode: true,
            think_content: String::new(),
            auto_scroll: true,
            max_scroll: 0,
            cwd,
            skill_manager,
            mcp_manager,
            mcp_clients: HashMap::new(),
            terminal_blocks: Vec::new(),
            terminal_hit_areas: Vec::new(),
            cancel_request: Arc::new(AtomicBool::new(false)),
            last_ctrl_c: None,
            agent_state: AgentState::Loading,
        })
    }

    pub async fn initialize(&mut self) {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        self.agent_state = AgentState::Idle;
        self.status.message = "就绪".to_string();
    }

    pub fn current_session(&self) -> &Session {
        &self.sessions[self.current_session]
    }

    pub fn current_session_mut(&mut self) -> &mut Session {
        &mut self.sessions[self.current_session]
    }

    pub fn append_user_message(&mut self, input: &str) {
        tracing::debug!("[STATE] Appending user message: '{}'", input);
        let user_msg = Message::new("user", input);
        self.current_session_mut().messages.push(user_msg);
        self.current_session_mut().updated_at = Local::now();
        self.auto_scroll = true;
        self.scroll_offset = 0;
    }

    fn is_simple_cd(cmd: &str) -> Option<&str> {
        let trimmed = cmd.trim();
        if let Some(rest) = trimmed.strip_prefix("cd ") {
            let rest = rest.trim();
            if rest.contains("&&") || rest.contains("||") || rest.contains(";") || rest.contains("|") {
                return None;
            }
            Some(rest)
        } else {
            None
        }
    }

    pub async fn execute_terminal_command(&mut self, cmd: &str) -> String {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return String::new();
        }

        if let Some(path) = Self::is_simple_cd(trimmed) {
            let new_cwd = if path.is_empty() {
                self.cwd.clone()
            } else {
                let target = self.cwd.join(path);
                if target.is_dir() {
                    target
                } else {
                    self.cwd.clone()
                }
            };
            self.cwd = new_cwd;
            let msg = format!("$ cd {}\n(当前目录: {})", path, self.cwd.display());
            let mut message = Message::new("system", &msg);
            message.terminal_index = None;
            self.current_session_mut().messages.push(message);
            self.auto_scroll = true;
            self.scroll_offset = 0;
            return msg;
        }

        let output = TokioCommand::new("sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(&self.cwd)
            .output()
            .await;

        let (stdout, stderr) = match output {
            Ok(out) => (String::from_utf8_lossy(&out.stdout).to_string(),
                        String::from_utf8_lossy(&out.stderr).to_string()),
            Err(e) => (String::new(), format!("Error: {}", e)),
        };

        let result = if !stderr.is_empty() {
            format!("{}\n{}", stderr, stdout).trim().to_string()
        } else {
            stdout.trim().to_string()
        };

        let block = TerminalBlock {
            command: cmd.to_string(),
            output: result.clone(),
            expanded: false,
        };
        self.terminal_blocks.push(block);
        let block_idx = self.terminal_blocks.len() - 1;

        let mut msg = Message::new("tool", cmd);
        msg.terminal_index = Some(block_idx);
        self.current_session_mut().messages.push(msg);
        self.auto_scroll = true;
        self.scroll_offset = 0;
        result
    }

    pub async fn process_input_async(
        arc_state: Arc<Mutex<AppState>>,
        event_tx: mpsc::UnboundedSender<Event>,
    ) {
        tracing::debug!("[STATE] process_input_async started");
        let cancel_request = {
            let state = arc_state.lock().await;
            state.cancel_request.clone()
        };
        cancel_request.store(false, Ordering::SeqCst);

        {
            let mut state = arc_state.lock().await;
            state.agent_state = AgentState::Generating;
            state.streaming = true;
            let _ = event_tx.send(Event::Tick);
        }

        let (config, initial_messages, cwd) = {
            let state = arc_state.lock().await;
            let config = state.config.clone();
            let messages = state.current_session().messages.clone();
            let cwd = state.cwd.clone();
            (config, messages, cwd)
        };

        let mut system_prompt = config.system_prompt.clone()
            .unwrap_or_else(default_system_prompt);

        system_prompt = format!("{}\n当前工作目录: {}", system_prompt, cwd.display());

        let mut req_messages = vec![Message::new("system", &system_prompt)];

        if let Some(last_user_msg) = initial_messages.iter().rev().find(|m| m.role == "user") {
            let trimmed = last_user_msg.content.trim();
            if trimmed.starts_with('/') {
                let first_word_end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
                let skill_name = &trimmed[1..first_word_end];
                let skill_content_opt = {
                    let state = arc_state.lock().await;
                    state.skill_manager.get_skill_content(skill_name)
                };
                if let Some(content) = skill_content_opt {
                    req_messages.push(Message::new("system", &format!("[Skill: {}]\n{}", skill_name, content)));
                }
            }
        }

        let mut cleaned_messages = Vec::new();
        for mut msg in initial_messages {
            msg.terminal_index = None;
            cleaned_messages.push(msg);
        }
        req_messages.extend(cleaned_messages);

        let session_id = {
            let state = arc_state.lock().await;
            state.current_session().id
        };
        let session_clone = {
            let state = arc_state.lock().await;
            state.current_session().clone()
        };
        if !session_clone.title_generated {
            let config_clone = config.clone();
            let msgs_for_title = req_messages.clone();
            let event_tx_clone = event_tx.clone();
            tokio::spawn(async move {
                match crate::api::client::generate_session_title(&config_clone, msgs_for_title).await {
                    Ok(title) => {
                        let _ = event_tx_clone.send(Event::SessionTitle(session_id, title));
                    }
                    Err(_) => {}
                }
            });
        }

        let max_iterations = 10;
        let mut final_answer = String::new();
        let mut current_cwd = cwd.clone();
        let mut cancelled = false;

        for _ in 0..max_iterations {
            if cancel_request.load(Ordering::SeqCst) {
                cancelled = true;
                break;
            }

            let chat_result = match crate::api::client::chat(&config, req_messages.clone()).await {
                Ok(r) => r,
                Err(e) => {
                    let err_msg = format!("API error: {}", e);
                    let mut state = arc_state.lock().await;
                    state.show_error(err_msg.clone());
                    state.agent_state = AgentState::Error;
                    let _ = event_tx.send(Event::ApiError(err_msg));
                    let _ = event_tx.send(Event::Tick);
                    return;
                }
            };

            if cancel_request.load(Ordering::SeqCst) {
                cancelled = true;
                break;
            }

            let assistant_content = chat_result.content.clone();
            let tool_calls_vec = chat_result.tool_calls.clone();

            {
                let mut state = arc_state.lock().await;
                let usage = chat_result.usage.clone();
                state.current_session_mut().token_usage.prompt_tokens += usage.prompt_tokens;
                state.current_session_mut().token_usage.completion_tokens += usage.completion_tokens;
                state.current_session_mut().token_usage.total_tokens += usage.total_tokens;
                let _ = event_tx.send(Event::Tick);
            }

            let assistant_msg = Message {
                role: "assistant".to_string(),
                content: assistant_content.clone(),
                tool_calls: if tool_calls_vec.is_empty() { None } else { Some(tool_calls_vec.clone()) },
                tool_call_id: None,
                terminal_index: None,
            };

            {
                let mut state = arc_state.lock().await;
                state.current_session_mut().messages.push(assistant_msg.clone());
                state.auto_scroll = true;
                state.scroll_offset = 0;
                let _ = event_tx.send(Event::Tick);
            }

            req_messages.push(assistant_msg);

            if tool_calls_vec.is_empty() {
                final_answer = assistant_content;
                break;
            }

            {
                let mut state = arc_state.lock().await;
                state.agent_state = AgentState::WaitingForTool;
                state.streaming = true;
                let _ = event_tx.send(Event::Tick);
            }

            for tool_call in &tool_calls_vec {
                let tool_name = tool_call.function.name.clone();
                let tool_args = tool_call.function.arguments.clone();
                let tool_result_str;
                let mut block_idx_for_msg = None;

                let mcp_name = {
                    let state = arc_state.lock().await;
                    let mut found = None;
                    for (name, _) in state.mcp_clients.iter() {
                        if let Some(client) = state.mcp_clients.get(name) {
                            if let Ok(client_guard) = client.try_lock() {
                                let tools = client_guard.tools.lock().await;
                                if tools.iter().any(|t| t.name == tool_name) {
                                    found = Some(name.clone());
                                    break;
                                }
                            }
                        }
                    }
                    found
                };

                if let Some(mcp_name) = mcp_name {
                    let client_opt = {
                        let state = arc_state.lock().await;
                        state.mcp_clients.get(&mcp_name).cloned()
                    };
                    if let Some(client_arc) = client_opt {
                        let client_guard = client_arc.lock().await;
                        let timeout = config.timeout_secs;
                        match client_guard.call_tool(&tool_name, tool_args, timeout).await {
                            Ok(value) => {
                                tool_result_str = if let Some(s) = value.as_str() {
                                    s.to_string()
                                } else {
                                    value.to_string()
                                };
                            }
                            Err(e) => {
                                tool_result_str = format!("MCP call error: {}", e);
                            }
                        }
                    } else {
                        tool_result_str = format!("MCP client '{}' not found", mcp_name);
                    }
                } else if tool_name == "run_terminal_command" {
                    let cmd = if tool_args.is_string() {
                        let s = tool_args.as_str().unwrap_or("");
                        let v: Value = serde_json::from_str(s).unwrap_or(Value::Null);
                        v.get("command").and_then(|c| c.as_str()).unwrap_or("").to_string()
                    } else {
                        tool_args.get("command").and_then(|c| c.as_str()).unwrap_or("").to_string()
                    };
                    let trimmed_cmd = cmd.trim();
                    if let Some(path) = Self::is_simple_cd(trimmed_cmd) {
                        let new_cwd = if path.is_empty() {
                            current_cwd.clone()
                        } else {
                            let target = current_cwd.join(path);
                            if target.is_dir() {
                                target
                            } else {
                                current_cwd.clone()
                            }
                        };
                        current_cwd = new_cwd;
                        {
                            let mut state = arc_state.lock().await;
                            state.cwd = current_cwd.clone();
                            let msg = format!("$ cd {}\n(当前目录: {})", path, state.cwd.display());
                            let mut message = Message::new("system", &msg);
                            message.terminal_index = None;
                            state.current_session_mut().messages.push(message);
                            state.auto_scroll = true;
                            state.scroll_offset = 0;
                            let _ = event_tx.send(Event::Tick);
                        }
                        tool_result_str = String::new();
                    } else {
                        let output = TokioCommand::new("sh")
                            .arg("-c")
                            .arg(&cmd)
                            .current_dir(&current_cwd)
                            .output()
                            .await;
                        let (stdout, stderr) = match output {
                            Ok(out) => (String::from_utf8_lossy(&out.stdout).to_string(),
                                        String::from_utf8_lossy(&out.stderr).to_string()),
                            Err(e) => (String::new(), format!("Error: {}", e)),
                        };
                        let result = if !stderr.is_empty() {
                            format!("{}\n{}", stderr, stdout).trim().to_string()
                        } else {
                            stdout.trim().to_string()
                        };
                        tool_result_str = format!("$ {}\n{}", cmd, result);
                        {
                            let mut state = arc_state.lock().await;
                            let block = TerminalBlock {
                                command: cmd.clone(),
                                output: result.clone(),
                                expanded: false,
                            };
                            state.terminal_blocks.push(block);
                            block_idx_for_msg = Some(state.terminal_blocks.len() - 1);
                            let _ = event_tx.send(Event::Tick);
                        }
                    }
                } else if tool_name == "list_installed_skills" {
                    let skills = {
                        let state = arc_state.lock().await;
                        state.skill_manager.skills.clone()
                    };
                    if skills.is_empty() {
                        tool_result_str = "No skills installed.".to_string();
                    } else {
                        let mut result = String::from("Installed skills:\n");
                        for skill in skills {
                            result.push_str(&format!("- {} (v{}): {}\n", skill.schema.name, skill.schema.version, skill.schema.description));
                        }
                        tool_result_str = result;
                    }
                } else if tool_name == "web_search" {
                    let query = if tool_args.is_string() {
                        let s = tool_args.as_str().unwrap_or("");
                        let v: Value = serde_json::from_str(s).unwrap_or(Value::Null);
                        v.get("query").and_then(|q| q.as_str()).unwrap_or("").to_string()
                    } else {
                        tool_args.get("query").and_then(|q| q.as_str()).unwrap_or("").to_string()
                    };
                    let api_key = {
                        let state = arc_state.lock().await;
                        state.config.tavily_api_key.clone()
                    };
                    let result_str = if let Some(key) = api_key {
                        let client = reqwest::Client::new();
                        let response = client.post("https://api.tavily.com/search")
                            .bearer_auth(key)
                            .json(&serde_json::json!({
                                "query": query,
                                "search_depth": "basic"
                            }))
                            .send()
                            .await;
                        match response {
                            Ok(resp) => {
                                if resp.status().is_success() {
                                    let data: Value = resp.json().await.unwrap_or(Value::Null);
                                    let results = data.get("results")
                                        .and_then(|r| r.as_array())
                                        .map(|arr| arr.as_slice())
                                        .unwrap_or(&[]);
                                    let mut result_str = String::new();
                                    for (i, item) in results.iter().enumerate() {
                                        let title = item.get("title").and_then(|t| t.as_str()).unwrap_or("No title");
                                        let url = item.get("url").and_then(|u| u.as_str()).unwrap_or("");
                                        let content = item.get("content").and_then(|c| c.as_str()).unwrap_or("");
                                        result_str.push_str(&format!("{}. {}: {}\n   URL: {}\n   Content: {}\n", i+1, title, content, url, content));
                                    }
                                    if result_str.is_empty() {
                                        result_str = "No results found.".to_string();
                                    }
                                    result_str
                                } else {
                                    let status = resp.status();
                                    let text = resp.text().await.unwrap_or_default();
                                    format!("Tavily API error {}: {}", status, text)
                                }
                            }
                            Err(e) => {
                                format!("Failed to call Tavily API: {}", e)
                            }
                        }
                    } else {
                        "Error: Tavily API key not configured. Set CYPHER_TAVILY_API_KEY environment variable or in config.".to_string()
                    };
                    {
                        let mut state = arc_state.lock().await;
                        let block = TerminalBlock {
                            command: format!("web_search: {}", query),
                            output: result_str.clone(),
                            expanded: false,
                        };
                        state.terminal_blocks.push(block);
                        block_idx_for_msg = Some(state.terminal_blocks.len() - 1);
                        let _ = event_tx.send(Event::Tick);
                    }
                    tool_result_str = result_str;
                } else {
                    tool_result_str = format!("Unknown tool: {}", tool_name);
                }

                let tool_msg = Message {
                    role: "tool".to_string(),
                    content: tool_result_str.clone(),
                    tool_calls: None,
                    tool_call_id: Some(tool_call.id.clone()),
                    terminal_index: block_idx_for_msg,
                };
                req_messages.push(tool_msg.clone());
                {
                    let mut state = arc_state.lock().await;
                    state.current_session_mut().messages.push(tool_msg);
                    state.auto_scroll = true;
                    state.scroll_offset = 0;
                    let _ = event_tx.send(Event::Tick);
                }
            }
        }

        {
            let mut state = arc_state.lock().await;
            state.streaming = false;
            state.auto_scroll = true;
            state.scroll_offset = 0;
            state.think_content.clear();

            if cancelled {
                state.agent_state = AgentState::Interrupted;
            } else if !final_answer.is_empty() {
                state.agent_state = AgentState::Idle;
            } else {
                state.agent_state = AgentState::Idle;
                let mut need_push = true;
                if let Some(last) = state.current_session_mut().messages.last_mut() {
                    if last.role == "assistant" && last.content.is_empty() {
                        last.content = "任务完成，但没有产生文本回复。".to_string();
                        need_push = false;
                    }
                }
                if need_push {
                    let msg = Message::new("assistant", "任务完成，但没有产生文本回复。");
                    state.current_session_mut().messages.push(msg);
                }
            }

            let session_to_save = state.current_session().clone();
            let dir = state.session_dir.clone();
            drop(state);
            let _ = Self::save_session_async(session_to_save, dir).await;
        }
        let _ = event_tx.send(Event::ApiDone);
        let _ = event_tx.send(Event::Tick);
        tracing::debug!("[STATE] process_input_async completed");
    }

    async fn save_session_async(session: Session, dir: PathBuf) -> Result<()> {
        let json = serde_json::to_string_pretty(&session)?;
        let path = dir.join(format!("{}.json", session.id));
        fs::write(path, json).await?;
        Ok(())
    }

    pub fn finish_stream(&mut self) {
        self.streaming = false;
        self.auto_scroll = true;
        self.scroll_offset = 0;
        let now = Local::now();
        self.current_session_mut().updated_at = now;
    }

    pub fn show_error(&mut self, err: String) {
        self.status.last_error = Some(err);
        self.streaming = false;
        self.agent_state = AgentState::Error;
    }

    pub fn tick(&mut self) {
        self.last_tick = Instant::now();
    }

    pub fn create_new_session(&mut self) {
        let session = Session {
            id: Uuid::new_v4(),
            name: "New Chat".to_string(),
            messages: Vec::new(),
            created_at: Local::now(),
            updated_at: Local::now(),
            token_usage: TokenUsage::default(),
            title_generated: false,
        };
        self.sessions.push_back(session);
        self.current_session = self.sessions.len() - 1;
        self.session_selector_selected = self.current_session;
        self.think_content.clear();
        self.auto_scroll = true;
        self.scroll_offset = 0;
        self.max_scroll = 0;
    }

    pub fn update_session_title(&mut self, session_id: Uuid, title: String) {
        if let Some(index) = self.sessions.iter().position(|s| s.id == session_id) {
            self.sessions[index].name = title;
            self.sessions[index].title_generated = true;
            let session = &self.sessions[index];
            let dir = self.session_dir.clone();
            let session_clone = session.clone();
            tokio::spawn(async move {
                let _ = Self::save_session_async(session_clone, dir).await;
            });
        }
    }

    pub fn open_session_selector(&mut self) {
        self.show_session_selector = true;
        self.session_selector_selected = self.current_session;
    }

    pub fn close_session_selector(&mut self) {
        self.show_session_selector = false;
    }

    pub fn toggle_session_selector(&mut self) {
        if self.show_session_selector {
            self.close_session_selector();
        } else {
            self.open_session_selector();
        }
    }

    pub fn select_session_by_index(&mut self, index: usize) {
        if index < self.sessions.len() {
            self.current_session = index;
            self.input.buffer.clear();
            self.input.cursor = 0;
            self.scroll_offset = 0;
            self.think_content.clear();
            self.auto_scroll = true;
            self.max_scroll = 0;
        }
    }

    pub fn current_user_messages(&self) -> Vec<Message> {
        self.current_session().messages.iter()
            .filter(|m| m.role == "user")
            .cloned()
            .collect()
    }

    pub fn open_rollback_selector(&mut self) {
        let user_msgs = self.current_user_messages();
        if user_msgs.is_empty() {
            return;
        }
        self.show_rollback_selector = true;
        self.rollback_selected = user_msgs.len() - 1;
    }

    pub fn close_rollback_selector(&mut self) {
        self.show_rollback_selector = false;
    }

    pub fn perform_rollback(&mut self) {
        let mut user_indices = Vec::new();
        for (i, msg) in self.current_session().messages.iter().enumerate() {
            if msg.role == "user" {
                user_indices.push(i);
            }
        }
        if user_indices.is_empty() {
            return;
        }
        let selected_user_idx = self.rollback_selected.min(user_indices.len() - 1);
        let cut_index = user_indices[selected_user_idx];
        self.current_session_mut().messages.truncate(cut_index);
        self.think_content.clear();
        self.auto_scroll = true;
        self.scroll_offset = 0;
        self.max_scroll = 0;
    }

    pub fn open_skill_selector(&mut self) {
        self.show_skill_selector = true;
        self.skill_selector_selected = 0;
    }

    pub fn close_skill_selector(&mut self) {
        self.show_skill_selector = false;
    }

    pub fn toggle_skill_selector(&mut self) {
        if self.show_skill_selector {
            self.close_skill_selector();
        } else {
            self.open_skill_selector();
        }
    }

    pub fn select_skill_by_index(&mut self, index: usize) {
        if index < self.skill_manager.skills.len() {
            if let Some(content) = self.skill_manager.get_skill_content(&self.skill_manager.skills[index].schema.name) {
                let msg = Message::new("system", &format!("[Skill: {}]\n{}", self.skill_manager.skills[index].schema.name, content));
                self.current_session_mut().messages.push(msg);
                self.auto_scroll = true;
                self.scroll_offset = 0;
            }
        }
        self.close_skill_selector();
    }

    // ---- MCP Methods ----

    pub fn open_mcp_selector(&mut self) {
        if let Err(e) = self.mcp_manager.load_mcps() {
            tracing::warn!("Failed to reload MCPs: {}", e);
        }
        self.show_mcp_selector = true;
        self.mcp_selector_selected = 0;
    }

    pub fn close_mcp_selector(&mut self) {
        self.show_mcp_selector = false;
    }

    pub fn toggle_mcp_selector(&mut self) {
        if self.show_mcp_selector {
            self.close_mcp_selector();
        } else {
            self.open_mcp_selector();
        }
    }

    pub fn select_mcp_by_index(&mut self, index: usize) {
        if index < self.mcp_manager.mcps.len() {
            let mcp_name = self.mcp_manager.mcps[index].schema.name.clone();
            if let Some(content) = self.mcp_manager.get_mcp_content(&mcp_name) {
                let msg = Message::new("system", &format!("[MCP: {}]\n{}\n\nStarting MCP server...", mcp_name, content));
                self.current_session_mut().messages.push(msg);
                self.auto_scroll = true;
                self.scroll_offset = 0;
            }
        }
        self.close_mcp_selector();
    }

    pub fn get_selected_mcp_name(&self) -> Option<String> {
        if self.show_mcp_selector && self.mcp_selector_selected < self.mcp_manager.mcps.len() {
            Some(self.mcp_manager.mcps[self.mcp_selector_selected].schema.name.clone())
        } else {
            None
        }
    }

    pub async fn start_mcp_client(&mut self, name: &str) -> Result<()> {
        let mcp_schema = self.mcp_manager.mcps.iter()
            .find(|m| m.schema.name == name)
            .map(|m| m.schema.clone())
            .ok_or_else(|| anyhow::anyhow!("MCP not found: {}", name))?;

        if self.mcp_clients.contains_key(name) {
            return Ok(());
        }

        let client = McpClient::new(
            &mcp_schema.command,
            &mcp_schema.args,
            &mcp_schema.env,
            self.config.timeout_secs,
        ).await?;

        let tools = client.get_tools().await;
        for tool in tools {
            if !self.config.tools.iter().any(|t| t.name == tool.name) {
                self.config.tools.push(tool);
            }
        }

        self.mcp_clients.insert(name.to_string(), Arc::new(Mutex::new(client)));
        Ok(())
    }

    fn save_session(&self, session: &Session) -> Result<()> {
        let path = self.session_dir.join(format!("{}.json", session.id));
        let json = serde_json::to_string_pretty(session)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn save_current_session(&self) -> Result<()> {
        let session = self.current_session();
        self.save_session(session)
    }
}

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
