use anyhow::Result;
use ratatui::Terminal;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;

use crate::{
    command,
    event::{Event, EventHandler},
    state::AppState,
    state_machine::AgentState,
    ui,
    ui::frame::FrameGate,
    api::types::Message,
};

pub struct App {
    should_quit: bool,
    gate: FrameGate,
}

impl App {
    pub fn new() -> Self {
        Self {
            should_quit: false,
            gate: FrameGate::default(),
        }
    }

    pub async fn run<B: ratatui::backend::Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        mut events: EventHandler,
        state_arc: Arc<Mutex<AppState>>,
    ) -> Result<()> {
        {
            let state_clone = state_arc.clone();
            tokio::spawn(async move {
                let mut state = state_clone.lock().await;
                state.initialize().await;
            });
        }

        let event_sender = events.sender();

        loop {
            self.draw_if_changed(terminal, &state_arc).await?;

            tokio::select! {
                maybe_event = events.next() => {
                    if let Some(event) = maybe_event {
                        match event {
                            Event::Key(key) => {
                                let mut state = state_arc.lock().await;
                                let current_state = state.agent_state.clone();
                                if key.kind == crossterm::event::KeyEventKind::Press {
                                    if state.show_session_selector || state.show_rollback_selector || state.show_skill_selector || state.show_mcp_selector {
                                        match key.code {
                                            crossterm::event::KeyCode::Esc | crossterm::event::KeyCode::Char('q') => {
                                                state.close_session_selector();
                                                state.close_rollback_selector();
                                                state.close_skill_selector();
                                                state.close_mcp_selector();
                                            }
                                            crossterm::event::KeyCode::Up => {
                                                if state.show_session_selector {
                                                    state.session_selector_selected = state.session_selector_selected.saturating_sub(1);
                                                } else if state.show_rollback_selector {
                                                    state.rollback_selected = state.rollback_selected.saturating_sub(1);
                                                } else if state.show_skill_selector {
                                                    state.skill_selector_selected = state.skill_selector_selected.saturating_sub(1);
                                                } else if state.show_mcp_selector {
                                                    state.mcp_selector_selected = state.mcp_selector_selected.saturating_sub(1);
                                                }
                                            }
                                            crossterm::event::KeyCode::Down => {
                                                if state.show_session_selector {
                                                    let len = state.sessions.len();
                                                    if len > 0 {
                                                        state.session_selector_selected = (state.session_selector_selected + 1).min(len - 1);
                                                    }
                                                } else if state.show_rollback_selector {
                                                    let len = state.current_user_messages().len();
                                                    if len > 0 {
                                                        state.rollback_selected = (state.rollback_selected + 1).min(len - 1);
                                                    }
                                                } else if state.show_skill_selector {
                                                    let len = state.skill_manager.skills.len();
                                                    if len > 0 {
                                                        state.skill_selector_selected = (state.skill_selector_selected + 1).min(len - 1);
                                                    }
                                                } else if state.show_mcp_selector {
                                                    let len = state.mcp_manager.mcps.len();
                                                    if len > 0 {
                                                        state.mcp_selector_selected = (state.mcp_selector_selected + 1).min(len - 1);
                                                    }
                                                }
                                            }
                                            crossterm::event::KeyCode::Enter => {
                                                if state.show_session_selector {
                                                    let idx = state.session_selector_selected;
                                                    state.select_session_by_index(idx);
                                                    state.close_session_selector();
                                                } else if state.show_rollback_selector {
                                                    state.perform_rollback();
                                                    state.close_rollback_selector();
                                                } else if state.show_skill_selector {
                                                    let idx = state.skill_selector_selected;
                                                    state.select_skill_by_index(idx);
                                                    state.close_skill_selector();
                                                } else if state.show_mcp_selector {
                                                    let idx = state.mcp_selector_selected;
                                                    if idx < state.mcp_manager.mcps.len() {
                                                        let name = state.mcp_manager.mcps[idx].schema.name.clone();
                                                        state.select_mcp_by_index(idx);
                                                        let tx = event_sender.clone();
                                                        let _ = tx.send(Event::StartMcp(name));
                                                    }
                                                    state.close_mcp_selector();
                                                }
                                            }
                                            _ => {}
                                        }
                                    } else {
                                        match key.code {
                                            crossterm::event::KeyCode::Char('c')
                                                if key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) =>
                                            {
                                                if !current_state.is_idle() && current_state != AgentState::Loading {
                                                    state.cancel_request.store(true, std::sync::atomic::Ordering::SeqCst);
                                                    state.agent_state = AgentState::Interrupted;
                                                    state.last_ctrl_c = None;
                                                } else {
                                                    let now = Instant::now();
                                                    if let Some(last) = state.last_ctrl_c {
                                                        if now.duration_since(last).as_millis() < 500 {
                                                            self.should_quit = true;
                                                        } else {
                                                            state.last_ctrl_c = Some(now);
                                                        }
                                                    } else {
                                                        state.last_ctrl_c = Some(now);
                                                    }
                                                }
                                            }
                                            _ => {
                                                state.input.handle_key(key);
                                                if key.kind == crossterm::event::KeyEventKind::Press {
                                                    match key.code {
                                                        crossterm::event::KeyCode::Enter => {
                                                            if !current_state.is_idle() && current_state != AgentState::Interrupted {
                                                                state.status.message = "AI 正在处理，请稍候...".to_string();
                                                            } else {
                                                                let input = state.input.take();
                                                                if !input.is_empty() {
                                                                    let trimmed = input.trim();
                                                                    if trimmed.starts_with('!') {
                                                                        let cmd = trimmed[1..].trim().to_string();
                                                                        if !cmd.is_empty() {
                                                                            state.execute_terminal_command(&cmd).await;
                                                                        }
                                                                    } else {
                                                                        let is_builtin = trimmed.starts_with('/') && {
                                                                            let cmd = trimmed.split_whitespace().next().unwrap_or("");
                                                                            matches!(cmd,
                                                                                "/help" | "/new" | "/clear" | "/model" | "/save" |
                                                                                "/rollback" | "/session" | "/skill" | "/mcp"
                                                                            )
                                                                        };

                                                                        if is_builtin {
                                                                            command::execute(&mut state, &input);
                                                                        } else {
                                                                            state.append_user_message(&input);
                                                                            state.status.message = "AI 正在处理...".to_string();
                                                                            drop(state);

                                                                            let state_clone = Arc::clone(&state_arc);
                                                                            let tx = event_sender.clone();
                                                                            tokio::spawn(async move {
                                                                                AppState::process_input_async(state_clone, tx).await;
                                                                            });
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        crossterm::event::KeyCode::PageUp => {
                                                            state.scroll_offset = state.scroll_offset.saturating_sub(10).min(state.max_scroll);
                                                            state.auto_scroll = false;
                                                        }
                                                        crossterm::event::KeyCode::PageDown => {
                                                            state.scroll_offset = (state.scroll_offset + 10).min(state.max_scroll);
                                                            state.auto_scroll = false;
                                                        }
                                                        crossterm::event::KeyCode::End => {
                                                            state.auto_scroll = true;
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Event::Mouse(mouse) => {
                                let mut state = state_arc.lock().await;
                                match mouse.kind {
                                    crossterm::event::MouseEventKind::ScrollUp => {
                                        if state.auto_scroll {
                                            state.scroll_offset = state.max_scroll.saturating_sub(3);
                                            state.auto_scroll = false;
                                        } else {
                                            state.scroll_offset = state.scroll_offset.saturating_sub(3);
                                        }
                                    }
                                    crossterm::event::MouseEventKind::ScrollDown => {
                                        if !state.auto_scroll {
                                            state.scroll_offset = (state.scroll_offset + 3).min(state.max_scroll);
                                        }
                                    }
                                    crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
                                        let size = terminal.size().unwrap_or_default();
                                        let full_area = ratatui::layout::Rect::new(0, 0, size.width, size.height);
                                        let chunks = ui::layout::main_layout(full_area);
                                        let chat_area = chunks[0];
                                        let col = mouse.column;
                                        let row = mouse.row;
                                        if col >= chat_area.x && col < chat_area.x + chat_area.width &&
                                           row >= chat_area.y && row < chat_area.y + chat_area.height {
                                            let rel_y = row - chat_area.y - 1;
                                            let actual_scroll = if state.auto_scroll {
                                                state.max_scroll
                                            } else {
                                                state.scroll_offset
                                            };
                                            let content_line = (actual_scroll as i32 + rel_y as i32) as u16;
                                            let hit_block_idx = state.terminal_hit_areas.iter().find(|(start, end, _)| {
                                                *start <= content_line && content_line <= *end
                                            }).map(|(_, _, idx)| *idx);
                                            if let Some(idx) = hit_block_idx {
                                                if let Some(block) = state.terminal_blocks.get_mut(idx) {
                                                    block.expanded = !block.expanded;
                                                }
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            // 定时器只是把循环唤醒,让门控重新比对签名;画面没变就什么都不做。
                            // 它同时兜住那些改了状态却不发事件的路径(例如 initialize)。
                            Event::Tick => {}
                            Event::ApiChunk(_) => {}
                            Event::ApiDone => {
                                let mut state = state_arc.lock().await;
                                state.finish_stream();
                                if state.agent_state == AgentState::Generating || state.agent_state == AgentState::WaitingForTool {
                                    state.agent_state = AgentState::Idle;
                                }
                                state.status.message = "AI 处理完成".to_string();
                            }
                            Event::ApiError(err) => {
                                let mut state = state_arc.lock().await;
                                state.show_error(err);
                                state.agent_state = AgentState::Error;
                                state.status.message = "AI 出错".to_string();
                            }
                            Event::SessionTitle(session_id, title) => {
                                let mut state = state_arc.lock().await;
                                state.update_session_title(session_id, title);
                            }
                            Event::StartMcp(name) => {
                                let state_clone = state_arc.clone();
                                let tx = event_sender.clone();
                                tokio::spawn(async move {
                                    let result = {
                                        let mut state = state_clone.lock().await;
                                        state.start_mcp_client(&name).await
                                    };
                                    let msg = match &result {
                                        Ok(_) => format!("MCP '{}' started successfully, tools registered.", name),
                                        Err(e) => format!("MCP '{}' failed to start: {}", name, e),
                                    };
                                    let mut state = state_clone.lock().await;
                                    state.current_session_mut().messages.push(Message::new("system", &msg));
                                    state.auto_scroll = true;
                                    let _ = tx.send(Event::Tick);
                                });
                            }
                            Event::McpStarted(_, _) => {}
                            // Resize 由 draw_if_changed 里的尺寸比对覆盖
                            _ => {}
                        }
                    }
                }
            }

            if self.should_quit {
                break;
            }
        }

        Ok(())
    }

    /// 只在渲染签名或终端尺寸变化时重建这一帧。
    ///
    /// 未变化时既不重建 Buffer 也不写任何字节 —— `Terminal::draw` 末尾会无条件
    /// show_cursor/set_cursor,所以"少画一次"省掉的是整条重绘链路,而不只是 diff。
    async fn draw_if_changed<B: ratatui::backend::Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        state_arc: &Arc<Mutex<AppState>>,
    ) -> Result<()> {
        let size = terminal.size()?;
        let mut state = state_arc.lock().await;
        if self.gate.should_draw(&state, (size.width, size.height)) {
            terminal.draw(|f| {
                ui::draw(f, &mut state);
            })?;
        }
        Ok(())
    }
}
