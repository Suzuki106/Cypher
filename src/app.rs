use anyhow::Result;
use ratatui::Terminal;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::{
    command,
    event::{Event, EventHandler},
    state::AppState,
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
                                {
                                    let mut state = state_arc.lock().await;
                                    if state.show_session_selector {
                                        if key.kind == crossterm::event::KeyEventKind::Press {
                                            match key.code {
                                                crossterm::event::KeyCode::Up => {
                                                    state.session_selector_selected = state.session_selector_selected.saturating_sub(1);
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Down => {
                                                    let len = state.sessions.len();
                                                    if len > 0 {
                                                        state.session_selector_selected = (state.session_selector_selected + 1) % len;
                                                    }
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Enter => {
                                                    let idx = state.session_selector_selected;
                                                    state.select_session_by_index(idx);
                                                    state.close_session_selector();
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Esc => {
                                                    state.close_session_selector();
                                                    needs_redraw = true;
                                                }
                                                _ => {}
                                            }
                                        }
                                    } else if state.show_rollback_selector {
                                        if key.kind == crossterm::event::KeyEventKind::Press {
                                            match key.code {
                                                crossterm::event::KeyCode::Up => {
                                                    state.rollback_selected = state.rollback_selected.saturating_sub(1);
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Down => {
                                                    let len = state.current_user_messages().len();
                                                    if len > 0 {
                                                        state.rollback_selected = (state.rollback_selected + 1) % len;
                                                    }
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Enter => {
                                                    state.perform_rollback();
                                                    state.close_rollback_selector();
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Esc => {
                                                    state.close_rollback_selector();
                                                    needs_redraw = true;
                                                }
                                                _ => {}
                                            }
                                        }
                                    } else if state.show_skill_selector {
                                        if key.kind == crossterm::event::KeyEventKind::Press {
                                            match key.code {
                                                crossterm::event::KeyCode::Up => {
                                                    state.skill_selector_selected = state.skill_selector_selected.saturating_sub(1);
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Down => {
                                                    let len = state.skill_manager.skills.len();
                                                    if len > 0 {
                                                        state.skill_selector_selected = (state.skill_selector_selected + 1) % len;
                                                    }
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Enter => {
                                                    let idx = state.skill_selector_selected;
                                                    state.select_skill_by_index(idx);
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Esc => {
                                                    state.close_skill_selector();
                                                    needs_redraw = true;
                                                }
                                                _ => {}
                                            }
                                        }
                                    } else {
                                        if state.input.handle_key(key) {
                                            needs_redraw = true;
                                        }
                                        if key.kind == crossterm::event::KeyEventKind::Press {
                                            match key.code {
                                                crossterm::event::KeyCode::Char('c')
                                                    if key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) =>
                                                {
                                                    self.should_quit = true;
                                                }
                                                crossterm::event::KeyCode::Char('p')
                                                    if key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) =>
                                                {
                                                    state.toggle_session_selector();
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::Enter => {
                                                    let input = state.input.take();
                                                    if !input.is_empty() {
                                                        // 判断是否为内置指令：若是，立即执行；否则作为普通用户消息发送
                                                        let trimmed = input.trim();
                                                        let is_builtin = trimmed.starts_with('/') && {
                                                            let cmd = trimmed.split_whitespace().next().unwrap_or("");
                                                            matches!(cmd,
                                                                "/help" | "/new" | "/clear" | "/model" | "/save" |
                                                                "/rollback" | "/session" | "/skill"
                                                            )
                                                        };

                                                        if is_builtin {
                                                            command::execute(&mut state, &input);
                                                        } else {
                                                            // 普通用户消息（包括 /技能名 指令），作为用户消息发送
                                                            state.append_user_message(&input);
                                                            let state_clone = Arc::clone(&state_arc);
                                                            let tx = event_sender.clone();
                                                            tokio::spawn(async move {
                                                                AppState::process_input_async(state_clone, tx).await;
                                                            });
                                                        }
                                                        needs_redraw = true;
                                                    }
                                                }
                                                crossterm::event::KeyCode::PageUp => {
                                                    state.scroll_offset = state.scroll_offset.saturating_sub(10);
                                                    state.auto_scroll = false;
                                                    needs_redraw = true;
                                                }
                                                crossterm::event::KeyCode::PageDown => {
                                                    state.scroll_offset = state.scroll_offset.saturating_add(10);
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
                            Event::Mouse(mouse) => {
                                let mut state = state_arc.lock().await;
                                match mouse.kind {
                                    crossterm::event::MouseEventKind::ScrollUp => {
                                        if state.auto_scroll {
                                            state.scroll_offset = state.max_scroll;
                                            state.auto_scroll = false;
                                        }
                                        state.scroll_offset = state.scroll_offset.saturating_sub(3);
                                        needs_redraw = true;
                                    }
                                    crossterm::event::MouseEventKind::ScrollDown => {
                                        if state.auto_scroll {
                                            state.scroll_offset = state.max_scroll;
                                            state.auto_scroll = false;
                                        }
                                        state.scroll_offset = state.scroll_offset.saturating_add(3);
                                        needs_redraw = true;
                                    }
                                    _ => {}
                                }
                            }
                            Event::Tick => {
                                needs_redraw = true;
                            }
                            Event::ApiChunk(_) => {}
                            Event::ApiDone => {
                                let mut state = state_arc.lock().await;
                                state.finish_stream();
                                needs_redraw = true;
                            }
                            Event::ApiError(err) => {
                                let mut state = state_arc.lock().await;
                                state.show_error(err);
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
