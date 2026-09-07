use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use uuid::Uuid;
use serde::{Serialize, Deserialize};
use tokio::sync::mpsc;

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
    // 思考模式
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
            thinking_mode: false,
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

    pub fn append_stream_chunk(&mut self, chunk: String) {
        // 如果有思考模式，尝试解析 <think> 标签
        if self.thinking_mode {
            if let Some((think, main)) = self.extract_think_blocks(&chunk) {
                // 追加思考内容
                if !think.is_empty() {
                    self.think_content.push_str(&think);
                }
                // 追加正文内容（已移除所有 think 块）
                if !main.is_empty() {
                    if let Some(last_msg) = self.current_session_mut().messages.last_mut() {
                        if last_msg.role == "assistant" {
                            last_msg.content.push_str(&main);
                        }
                    }
                }
            } else {
                // 没有 think 标签，直接追加整个 chunk 到正文
                if let Some(last_msg) = self.current_session_mut().messages.last_mut() {
                    if last_msg.role == "assistant" {
                        last_msg.content.push_str(&chunk);
                    }
                }
            }
        } else {
            if let Some(last_msg) = self.current_session_mut().messages.last_mut() {
                if last_msg.role == "assistant" {
                    last_msg.content.push_str(&chunk);
                }
            }
        }
        self.auto_scroll = true;
    }

    // 提取所有 <think>...</think> 块，返回 (思考内容拼接, 移除think块后的正文)
    fn extract_think_blocks(&self, content: &str) -> Option<(String, String)> {
        let mut think_parts = String::new();
        let mut main_parts = String::new();
        let mut rest = content;
        let mut found_any = false;

        while let Some(start) = rest.find("<think>") {
            found_any = true;
            // 查找对应的闭合标签
            let end = rest.find("</think>")?;
            if start < end {
                // 提取思考内容
                think_parts.push_str(&rest[start + 7..end]);
                // 拼接 <think> 之前的部分
                main_parts.push_str(&rest[..start]);
                // 跳过整个 <think>...</think> 块
                rest = &rest[end + 8..];
            } else {
                // 异常，找不到闭合，直接退出
                return None;
            }
        }

        if found_any {
            // 拼接剩余的 rest 到 main_parts
            main_parts.push_str(rest);
            Some((think_parts, main_parts))
        } else {
            None
        }
    }

    pub fn process_input(
        &mut self,
        input: &str,
        event_tx: &mpsc::UnboundedSender<Event>,
    ) {
        // 如果输入以 ! 开头，执行终端命令
        if input.starts_with('!') {
            self.execute_terminal_command(&input[1..]);
            return;
        }

        if input.starts_with('/') {
            crate::command::execute(self, input);
            return;
        }

        // 构建发送给 API 的消息列表，确保 system_prompt 存在且严格
        let mut req_messages = Vec::new();
        let mut system_prompt = self.config.system_prompt.clone()
            .unwrap_or_else(|| {
                "You are an AI assistant in a terminal TUI environment. You MUST output ONLY PLAIN TEXT. STRICTLY FORBIDDEN: Do NOT use any Markdown formatting (**bold**, *italic*, `code`, # headers, - bullets, etc.). Be CONCISE: Limit answers to at most 3-5 sentences unless the user explicitly asks for more details. Use short, direct sentences. Avoid unnecessary explanations. If you need emphasis, use CAPITALIZATION or plain words, never asterisks or backticks. When thinking mode is enabled, you MUST output your internal reasoning inside <think>...</think> tags FIRST, then provide the final answer after the closing tag. ALWAYS use <think>...</think> even if your reasoning is empty. Never omit the tags.".to_string()
            });

        // 如果思考模式开启，追加指令
        if self.thinking_mode {
            system_prompt.push_str(" You MUST output your thinking process inside <think>...</think> tags first, then provide the final answer after the closing tag. Never omit the tags.");
        }

        req_messages.push(Message {
            role: "system".to_string(),
            content: system_prompt,
        });

        for msg in &self.current_session().messages {
            req_messages.push(msg.clone());
        }
        let user_msg = Message {
            role: "user".to_string(),
            content: input.to_string(),
        };
        req_messages.push(user_msg.clone());

        // 添加到当前会话
        let session = self.current_session_mut();
        session.messages.push(user_msg.clone());
        session.updated_at = Local::now();
        let assistant_msg = Message {
            role: "assistant".to_string(),
            content: String::new(),
        };
        session.messages.push(assistant_msg);
        session.updated_at = Local::now();
        self.auto_scroll = true;
        self.streaming = true;

        let _ = self.save_current_session();

        // 标题生成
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

        // 发起非流式请求（一次性获取完整回答）
        let config = self.config.clone();
        let messages = req_messages.clone();
        let event_tx = event_tx.clone();
        tokio::spawn(async move {
            match crate::api::client::chat(&config, messages).await {
                Ok(content) => {
                    let _ = event_tx.send(Event::ApiChunk(content));
                    let _ = event_tx.send(Event::ApiDone);
                }
                Err(err) => {
                    let _ = event_tx.send(Event::ApiError(err.to_string()));
                }
            }
        });
    }

    // 执行终端命令，支持 cd 等持久操作
    fn execute_terminal_command(&mut self, cmd: &str) {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return;
        }

        // 如果命令是 cd，需要特殊处理（改变 cwd）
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
            // 向会话添加一条 system 消息表示当前目录
            let msg = Message {
                role: "system".to_string(),
                content: format!("$ cd {}\n(当前目录: {})", path, self.cwd.display()),
            };
            self.current_session_mut().messages.push(msg);
            self.auto_scroll = true;
            let _ = self.save_current_session();
            return;
        }

        // 其他命令：在 cwd 下执行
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

        // 将命令和输出作为一条 system 消息加入会话
        let terminal_msg = Message {
            role: "system".to_string(),
            content: format!("$ {}\n{}", cmd, result),
        };
        self.current_session_mut().messages.push(terminal_msg);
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
