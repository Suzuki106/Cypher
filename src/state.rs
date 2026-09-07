use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use uuid::Uuid;
use serde::{Serialize, Deserialize};
use tokio::sync::mpsc;
use serde_json::Value;

use crate::config::Config;
use crate::api::types::Message;
use crate::event::Event;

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
    // 思考模式：默认开启
    pub thinking_mode: bool,
    pub think_content: String,
    // 自动滚动到底部
    pub auto_scroll: bool,
    // 当前最大滚动偏移（由绘制时更新）
    pub max_scroll: u16,
    // 终端工作目录（持久化）
    pub cwd: PathBuf,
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
            .join("agent_tui")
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

        // 始终新建一个会话作为当前会话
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

        // 初始工作目录为当前目录
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

        Ok(Self {
            config,
            sessions,
            current_session,
            input: InputState::new(),
            status: StatusState {
                connected: false,
                message: "Disconnected".to_string(),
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
            thinking_mode: true, // 默认开启思考模式
            think_content: String::new(),
            auto_scroll: true,
            max_scroll: 0,
            cwd,
        })
    }

    pub fn current_session(&self) -> &Session {
        &self.sessions[self.current_session]
    }

    pub fn current_session_mut(&mut self) -> &mut Session {
        &mut self.sessions[self.current_session]
    }

    // 添加用户消息到会话（立即显示）
    pub fn append_user_message(&mut self, input: &str) {
        let user_msg = Message::new("user", input);
        self.current_session_mut().messages.push(user_msg);
        self.current_session_mut().updated_at = Local::now();
        self.auto_scroll = true;
        let _ = self.save_current_session();
    }

    // 附加内容到当前会话的最后一条 assistant 消息（兼容性方法）
    pub fn append_stream_chunk(&mut self, chunk: String) {
        if let Some(last_msg) = self.current_session_mut().messages.last_mut() {
            if last_msg.role == "assistant" {
                last_msg.content.push_str(&chunk);
            }
        }
    }

    // 执行工具调用，返回工具结果字符串
    fn execute_tool(&mut self, name: &str, args: &Value) -> Result<String> {
        match name {
            "run_terminal_command" => {
                // 处理 args 可能是字符串或对象的情况
                let cmd = if args.is_string() {
                    let s = args.as_str().unwrap_or("");
                    let v: Value = serde_json::from_str(s).unwrap_or(Value::Null);
                    v.get("command").and_then(|c| c.as_str()).unwrap_or("").to_string()
                } else {
                    args.get("command").and_then(|c| c.as_str()).unwrap_or("").to_string()
                };
                if cmd.is_empty() {
                    return Ok("Error: missing command argument".to_string());
                }
                Ok(self.execute_terminal_command(&cmd))
            }
            _ => Err(anyhow::anyhow!("Unknown tool: {}", name)),
        }
    }

    // 执行终端命令（原有逻辑），并返回结果字符串
    fn execute_terminal_command(&mut self, cmd: &str) -> String {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return String::new();
        }

        // 如果是 cd，持久化 cwd
        if let Some(path) = trimmed.strip_prefix("cd ") {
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
            self.current_session_mut().messages.push(Message::new("system", &msg));
            self.auto_scroll = true;
            let _ = self.save_current_session();
            return msg;
        }

        // 执行其他命令
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(&self.cwd)
            .output();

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

        let msg = format!("$ {}\n{}", cmd, result);
        self.current_session_mut().messages.push(Message::new("system", &msg));
        self.auto_scroll = true;
        let _ = self.save_current_session();
        msg
    }

    // 处理用户输入（异步，执行 ReAct 循环）
    pub async fn process_input(
        &mut self,
        _input: &str, // 参数未使用，避免警告
        event_tx: &mpsc::UnboundedSender<Event>,
    ) {
        // 用户消息已由 app.rs 添加，这里不再添加

        // 构建发送给 API 的消息列表
        let mut req_messages = Vec::new();
        let system_prompt = self.config.system_prompt.clone()
            .unwrap_or_else(default_system_prompt);
        req_messages.push(Message::new("system", &system_prompt));

        // 添加历史消息（包括刚添加的 user 消息）
        for msg in &self.current_session().messages {
            req_messages.push(msg.clone());
        }

        // 标题生成（异步执行）
        let session_id = self.current_session().id;
        if !self.current_session().title_generated {
            let config = self.config.clone();
            let messages_for_title = req_messages.clone();
            let event_tx = event_tx.clone();
            tokio::spawn(async move {
                match crate::api::client::generate_session_title(&config, messages_for_title).await {
                    Ok(title) => {
                        let _ = event_tx.send(Event::SessionTitle(session_id, title));
                    }
                    Err(_) => {}
                }
            });
        }

        // ReAct 循环
        let config = self.config.clone();
        let max_iterations = 10; // 防止死循环
        let mut final_content = String::new();

        for _ in 0..max_iterations {
            match crate::api::client::chat(&config, req_messages.clone()).await {
                Ok(result) => {
                    // 将 assistant 回复加入消息列表
                    let mut assistant_msg = Message::new("assistant", &result.content);
                    if !result.tool_calls.is_empty() {
                        assistant_msg.tool_calls = Some(result.tool_calls.clone());
                    }
                    req_messages.push(assistant_msg.clone());

                    // 如果没有任何工具调用，任务完成
                    if result.tool_calls.is_empty() {
                        final_content = result.content;
                        break;
                    }

                    // 执行每个工具调用，并将结果作为 tool 消息加入消息列表
                    for tool_call in &result.tool_calls {
                        // 使用嵌套的 function 字段访问名称和参数
                        let tool_result = self.execute_tool(&tool_call.function.name, &tool_call.function.arguments);
                        let content = tool_result.unwrap_or_else(|e| format!("Error: {}", e));

                        // 注意：execute_terminal_command 内部已经将命令和输出作为 system 消息添加到了会话，
                        // 这里不需要再次添加重复的 system 消息，只需将工具结果作为 role=tool 的消息加入 API 消息列表
                        let tool_msg = Message {
                            role: "tool".to_string(),
                            content: content.clone(),
                            tool_calls: None,
                            tool_call_id: Some(tool_call.id.clone()),
                        };
                        req_messages.push(tool_msg);
                    }

                    // 继续循环，让 AI 观察结果后决定下一步
                }
                Err(err) => {
                    final_content = format!("Error: {}", err);
                    break;
                }
            }
        }

        // 如果循环因达到最大次数退出但仍有 tool_calls，可能需要处理
        if final_content.is_empty() {
            final_content = "ReAct loop exceeded max iterations.".to_string();
        }

        // 更新会话：添加最终 assistant 消息
        let session = self.current_session_mut();
        session.messages.push(Message::new("assistant", &final_content));
        session.updated_at = Local::now();

        // 发送事件通知 UI 更新（只发送 ApiDone）
        let _ = event_tx.send(Event::ApiDone);

        self.streaming = false;
        self.auto_scroll = true;
        let _ = self.save_current_session();
    }

    pub fn finish_stream(&mut self) {
        self.streaming = false;
        let now = Local::now();
        self.current_session_mut().updated_at = now;
        let _ = self.save_current_session();
    }

    pub fn show_error(&mut self, err: String) {
        self.status.last_error = Some(err);
        self.streaming = false;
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
        self.max_scroll = 0;
        let _ = self.save_current_session();
    }

    pub fn update_session_title(&mut self, session_id: Uuid, title: String) {
        if let Some(index) = self.sessions.iter().position(|s| s.id == session_id) {
            self.sessions[index].name = title;
            self.sessions[index].title_generated = true;
            let session = &self.sessions[index];
            let _ = self.save_session(session);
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

    // 回退选择器相关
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
        self.max_scroll = 0;
        let _ = self.save_current_session();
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

// 默认系统提示的辅助函数（与 config.rs 中的 default_system_prompt 保持一致）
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
     You have access to tools. If you need to execute a terminal command, call the run_terminal_command tool. \
     For tasks like 'write a C++ program and run it', follow the ReAct loop: \
     1. Think inside <think> about what to do. \
     2. Act by calling the appropriate tool (e.g., create file, compile, run). \
     3. Observe the tool result. \
     4. Repeat until the task is complete. \
     Always incorporate tool results into your final answer."
        .to_string()
}
