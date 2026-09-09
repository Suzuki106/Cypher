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
};

pub struct App {
    should_quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self { should_quit: false }
    }

    pub async fn run<B: ratatui::backend::Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        mut events: EventHandler,
        state_arc: Arc<Mutex<AppState>>,
    ) -> Result<()> {
        {
            let mut state = state_arc.lock().await;
            terminal.draw(|f| {
                ui::draw(f, &mut state);
            })?;
        }

        {
            let state_clone = state_arc.clone();
            tokio::spawn(async move {
                let mut state = state_clone.lock().await;
                state.initialize().await;
            });
        }

        let event_sender = events.sender();

        loop {
            {
                let mut state = state_arc.lock().await;
                terminal.draw(|f| {
                    ui::draw(f, &mut state);
                })?;
            }

            tokio::select! {
                maybe_event = events.next() => {
                    if let Some(event) = maybe_event {
                        let mut needs_redraw = false;
                        match event {
                            Event::Key(key) => {
                                let mut state = state_arc.lock().await;
                                let current_state = state.agent_state.clone();
                                if key.kind == crossterm::event::KeyEventKind::Press {
                                    if state.show_session_selector || state.show_rollback_selector || state.show_skill_selector {
                                        match key.code {
                                            crossterm::event::KeyCode::Esc | crossterm::event::KeyCode::Char('q') => {
                                                state.close_session_selector();
                                                state.close_rollback_selector();
                                                state.close_skill_selector();
                                                needs_redraw = true;
                                            }
                                            crossterm::event::KeyCode::Up => {
                                                if state.show_session_selector {
                                                    state.session_selector_selected = state.session_selector_selected.saturating_sub(1);
                                                } else if state.show_rollback_selector {
                                                    state.rollback_selected = state.rollback_selected.saturating_sub(1);
                                                } else if state.show_skill_selector {
                                                    state.skill_selector_selected = state.skill_selector_selected.saturating_sub(1);
                                                }
                                                needs_redraw = true;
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
                                                }
                                                needs_redraw = true;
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
                                                }
                                                needs_redraw = true;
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
                                                    needs_redraw = true;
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
                                                if state.input.handle_key(key) {
                                                    needs_redraw = true;
                                                }
                                                if key.kind == crossterm::event::KeyEventKind::Press {
                                                    match key.code {
                                                        crossterm::event::KeyCode::Enter => {
                                                            if !current_state.is_idle() && current_state != AgentState::Interrupted {
                                                                state.status.message = "AI 正在处理，请稍候...".to_string();
                                                                needs_redraw = true;
                                                            } else {
                                                                let input = state.input.take();
                                                                if !input.is_empty() {
                                                                    let trimmed = input.trim();
                                                                    if trimmed.starts_with('!') {
                                                                        let cmd = trimmed[1..].trim().to_string();
                                                                        if !cmd.is_empty() {
                                                                            state.execute_terminal_command(&cmd).await;
                                                                        }
                                                                        // 输入已取走，需要刷新界面
                                                                        needs_redraw = true;
                                                                    } else {
                                                                        let is_builtin = trimmed.starts_with('/') && {
                                                                            let cmd = trimmed.split_whitespace().next().unwrap_or("");
                                                                            matches!(cmd,
                                                                                "/help" | "/new" | "/clear" | "/model" | "/save" |
                                                                                "/rollback" | "/session" | "/skill"
                                                                            )
                                                                        };

                                                                        if is_builtin {
                                                                            command::execute(&mut state, &input);
                                                                            // 界面需要更新
                                                                            needs_redraw = true;
                                                                        } else {
                                                                            state.append_user_message(&input);
                                                                            state.status.message = "AI 正在处理...".to_string();
                                                                            drop(state);

                                                                            let state_clone = Arc::clone(&state_arc);
                                                                            let tx = event_sender.clone();
                                                                            tokio::spawn(async move {
                                                                                AppState::process_input_async(state_clone, tx).await;
                                                                            });

                                                                            // 重新锁定仅用于保持逻辑完整性，实际无需使用
                                                                            let _state = state_arc.lock().await;
                                                                            needs_redraw = true;
                                                                        }
                                                                    }
                                                                } else {
                                                                    // 输入为空，但已经调用 take() 清空，仍需刷新输入框
                                                                    needs_redraw = true;
                                                                }
                                                            }
                                                        }
                                                        crossterm::event::KeyCode::PageUp => {
                                                            state.scroll_offset = state.scroll_offset.saturating_sub(10).min(state.max_scroll);
                                                            state.auto_scroll = false;
                                                            needs_redraw = true;
                                                        }
                                                        crossterm::event::KeyCode::PageDown => {
                                                            state.scroll_offset = (state.scroll_offset + 10).min(state.max_scroll);
                                                            state.auto_scroll = false;
                                                            needs_redraw = true;
                                                        }
                                                        crossterm::event::KeyCode::End => {
                                                            state.auto_scroll = true;
                                                            needs_redraw = true;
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
                                        needs_redraw = true;
                                    }
                                    crossterm::event::MouseEventKind::ScrollDown => {
                                        if !state.auto_scroll {
                                            state.scroll_offset = (state.scroll_offset + 3).min(state.max_scroll);
                                            needs_redraw = true;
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
                                                    needs_redraw = true;
                                                }
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            Event::Tick => {
                                needs_redraw = true;
                            }
                            Event::ApiChunk(_) => {
                                needs_redraw = true;
                            }
                            Event::ApiDone => {
                                let mut state = state_arc.lock().await;
                                state.finish_stream();
                                if state.agent_state == AgentState::Generating || state.agent_state == AgentState::WaitingForTool {
                                    state.agent_state = AgentState::Idle;
                                }
                                state.status.message = "AI 处理完成".to_string();
                                needs_redraw = true;
                            }
                            Event::ApiError(err) => {
                                let mut state = state_arc.lock().await;
                                state.show_error(err);
                                state.agent_state = AgentState::Error;
                                state.status.message = "AI 出错".to_string();
                                needs_redraw = true;
                            }
                            Event::SessionTitle(session_id, title) => {
                                let mut state = state_arc.lock().await;
                                state.update_session_title(session_id, title);
                                needs_redraw = true;
                            }
                            _ => {}
                        }

                        if needs_redraw {
                            let mut state = state_arc.lock().await;
                            terminal.draw(|f| {
                                ui::draw(f, &mut state);
                            })?;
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
}