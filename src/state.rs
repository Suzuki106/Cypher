use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use uuid::Uuid;
use serde::{Serialize, Deserialize};
use tokio::sync::{mpsc, Mutex};
use serde_json::Value;
use std::sync::Arc;

use crate::config::Config;
use crate::api::types::Message;
use crate::event::Event;
use crate::skills::SkillManager;

use tokio::process::Command as TokioCommand;
use tokio::fs;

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
    pub thinking_mode: bool,
    pub think_content: String,
    pub auto_scroll: bool,
    pub max_scroll: u16,
    pub cwd: PathBuf,
    pub skill_manager: SkillManager,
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
            show_skill_selector: false,
            skill_selector_selected: 0,
            thinking_mode: true,
            think_content: String::new(),
            auto_scroll: true,
            max_scroll: 0,
            cwd,
            skill_manager,
        })
    }

    pub fn current_session(&self) -> &Session {
        &self.sessions[self.current_session]
    }

    pub fn current_session_mut(&mut self) -> &mut Session {
        &mut self.sessions[self.current_session]
    }

    pub fn append_user_message(&mut self, input: &str) {
        let user_msg = Message::new("user", input);
        self.current_session_mut().messages.push(user_msg);
        self.current_session_mut().updated_at = Local::now();
        self.auto_scroll = true;
        self.scroll_offset = 0;
        // 不在此处保存，避免锁内IO
    }

    pub fn append_stream_chunk(&mut self, chunk: String) {
        if let Some(last_msg) = self.current_session_mut().messages.last_mut() {
            if last_msg.role == "assistant" {
                last_msg.content.push_str(&chunk);
            }
        }
    }

    async fn execute_terminal_command(&mut self, cmd: &str) -> String {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return String::new();
        }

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
            self.scroll_offset = 0;
            // 不保存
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

        let msg = format!("$ {}\n{}", cmd, result);
        self.current_session_mut().messages.push(Message::new("system", &msg));
        self.auto_scroll = true;
        self.scroll_offset = 0;
        // 不保存
        msg
    }

    // 异步 ReAct 循环
    pub async fn process_input_async(
        arc_state: Arc<Mutex<AppState>>,
        event_tx: mpsc::UnboundedSender<Event>,
    ) {
        let (config, initial_messages, cwd) = {
            let state = arc_state.lock().await;
            let config = state.config.clone();
            let messages = state.current_session().messages.clone();
            let cwd = state.cwd.clone();
            (config, messages, cwd)
        };

        let mut system_prompt = config.system_prompt.clone()
            .unwrap_or_else(default_system_prompt);

        // 将当前工作目录注入 system prompt
        system_prompt = format!("{}\n当前工作目录: {}", system_prompt, cwd.display());

        let mut req_messages = vec![Message::new("system", &system_prompt)];

        // 检查最近一条用户消息是否为技能指令，若是则注入技能内容
        if let Some(last_user_msg) = initial_messages.iter().rev().find(|m| m.role == "user") {
            let trimmed = last_user_msg.content.trim();
            if trimmed.starts_with('/') {
                let first_word_end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
                let skill_name = &trimmed[1..first_word_end]; // 去掉前导 '/'
                // 查找技能内容
                let skill_content_opt = {
                    let state = arc_state.lock().await;
                    state.skill_manager.get_skill_content(skill_name)
                };
                if let Some(content) = skill_content_opt {
                    // 将技能内容作为 system 消息插入
                    req_messages.push(Message::new("system", &format!("[Skill: {}]\n{}", skill_name, content)));
                }
            }
        }

        req_messages.extend(initial_messages);

        // 标题生成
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
        let mut think_content = String::new();
        let mut final_answer = String::new();
        let mut current_cwd = cwd.clone(); // 可变的工作目录，供命令执行使用

        for _ in 0..max_iterations {
            let chat_result = match crate::api::client::chat(&config, req_messages.clone()).await {
                Ok(r) => r,
                Err(e) => {
                    let err_msg = format!("API error: {}", e);
                    let mut state = arc_state.lock().await;
                    state.show_error(err_msg.clone());
                    let _ = event_tx.send(Event::ApiError(err_msg));
                    // 保存会话（异步，锁外）
                    let session_to_save = state.current_session().clone();
                    let dir = state.session_dir.clone();
                    drop(state);
                    let _ = Self::save_session_async(session_to_save, dir).await;
                    return;
                }
            };

            let (think_part, answer_part) = extract_think_content(&chat_result.content);
            if !think_part.is_empty() {
                think_content = think_part;
            }

            let assistant_msg = if chat_result.tool_calls.is_empty() {
                let content = if !answer_part.is_empty() { answer_part.clone() } else { chat_result.content.clone() };
                final_answer = content.clone();
                Message::new("assistant", &content)
            } else {
                let mut msg = Message::new("assistant", &chat_result.content);
                msg.tool_calls = Some(chat_result.tool_calls.clone());
                msg
            };

            {
                let mut state = arc_state.lock().await;
                state.think_content = think_content.clone();
                state.current_session_mut().messages.push(assistant_msg.clone());
                state.streaming = true;
                state.auto_scroll = true;
                state.scroll_offset = 0;
                // 不保存，锁外统一保存
            }
            let _ = event_tx.send(Event::Tick);

            req_messages.push(assistant_msg.clone());

            if chat_result.tool_calls.is_empty() {
                break;
            }

            for tool_call in &chat_result.tool_calls {
                let tool_name = tool_call.function.name.clone();
                let tool_args = tool_call.function.arguments.clone();
                let tool_result_str;

                // 在执行异步命令前，先释放锁，避免死锁
                // 对于需要执行外部命令的工具，我们传入 current_cwd 并在锁外执行
                if tool_name == "run_terminal_command" {
                    // 解析命令参数
                    let cmd = if tool_args.is_string() {
                        let s = tool_args.as_str().unwrap_or("");
                        let v: Value = serde_json::from_str(s).unwrap_or(Value::Null);
                        v.get("command").and_then(|c| c.as_str()).unwrap_or("").to_string()
                    } else {
                        tool_args.get("command").and_then(|c| c.as_str()).unwrap_or("").to_string()
                    };
                    // 处理 cd 命令，需要修改 current_cwd，并且更新 state.cwd
                    let trimmed_cmd = cmd.trim();
                    if let Some(path) = trimmed_cmd.strip_prefix("cd ") {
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
                        // 更新局部和全局
                        current_cwd = new_cwd;
                        // 获取锁更新 state.cwd 和会话
                        {
                            let mut state = arc_state.lock().await;
                            state.cwd = current_cwd.clone();
                            let msg = format!("$ cd {}\n(当前目录: {})", path, state.cwd.display());
                            state.current_session_mut().messages.push(Message::new("system", &msg));
                            state.auto_scroll = true;
                            state.scroll_offset = 0;
                            // 不保存
                        }
                        tool_result_str = String::new(); // 无额外输出
                    } else {
                        // 非 cd 命令，在锁外执行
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
                    }
                } else if tool_name == "list_installed_skills" {
                    // 读取技能列表，短暂锁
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
                } else {
                    tool_result_str = format!("Unknown tool: {}", tool_name);
                }

                // 创建 tool 消息并加入请求上下文和会话
                let tool_msg = Message {
                    role: "tool".to_string(),
                    content: tool_result_str.clone(),
                    tool_calls: None,
                    tool_call_id: Some(tool_call.id.clone()),
                };
                req_messages.push(tool_msg.clone());
                // 更新会话（锁内，但只改内存，不保存）
                {
                    let mut state = arc_state.lock().await;
                    state.current_session_mut().messages.push(tool_msg);
                    state.auto_scroll = true;
                    state.scroll_offset = 0;
                    // 不保存
                }
                let _ = event_tx.send(Event::Tick);
            }
        }

        // 循环结束，统一保存会话（在锁外异步保存）
        {
            let mut state = arc_state.lock().await;
            state.streaming = false;
            state.auto_scroll = true;
            state.scroll_offset = 0;
            state.think_content.clear();

            // 如果最终答案为空，尝试使用最后一次 assistant 消息的内容，或生成默认回复
            if final_answer.is_empty() {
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
            // 获取需要保存的 session 和目录
            let session_to_save = state.current_session().clone();
            let dir = state.session_dir.clone();
            drop(state);
            let _ = Self::save_session_async(session_to_save, dir).await;
        }
        let _ = event_tx.send(Event::ApiDone);
    }

    // 异步保存会话，避免在锁内执行IO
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
        // 不在此处保存，由 process_input_async 统一保存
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
        self.scroll_offset = 0;
        self.max_scroll = 0;
        // 不保存，首次创建后由下一次任务保存
    }

    pub fn update_session_title(&mut self, session_id: Uuid, title: String) {
        if let Some(index) = self.sessions.iter().position(|s| s.id == session_id) {
            self.sessions[index].name = title;
            self.sessions[index].title_generated = true;
            let session = &self.sessions[index];
            // 异步保存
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
        // 不保存，由下一次任务统一保存
    }

    // Skill selector methods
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
            // 显示 skill 内容作为 system 消息
            if let Some(content) = self.skill_manager.get_skill_content(&self.skill_manager.skills[index].schema.name) {
                let msg = Message::new("system", &format!("[Skill: {}]\n{}", self.skill_manager.skills[index].schema.name, content));
                self.current_session_mut().messages.push(msg);
                self.auto_scroll = true;
                self.scroll_offset = 0;
                // 不保存
            }
        }
        self.close_skill_selector();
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

// 提取思考内容
fn extract_think_content(text: &str) -> (String, String) {
    let re = regex::Regex::new(r"(?s)<think>(.*?)</think>").unwrap();
    if let Some(caps) = re.captures(text) {
        let think = caps.get(1).map_or("", |m| m.as_str()).trim().to_string();
        let rest = re.replace_all(text, "").trim().to_string();
        (think, rest)
    } else {
        (String::new(), text.trim().to_string())
    }
}

// 默认系统提示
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
     Always incorporate tool results into your final answer. \
     You also have access to skills. Skills are predefined knowledge or instruction files stored in the skills directory. \
     You can list installed skills using the list_installed_skills tool. \
     If a user asks about something that may be covered by a skill, you should check the skill list and read the relevant skill if needed. \
     The skill content is available to you when you call the list_installed_skills tool, which returns the names, descriptions, and versions of all installed skills."
        .to_string()
}
