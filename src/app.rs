use anyhow::Result;
use ratatui::Terminal;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};

use crate::{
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
        state: Arc<Mutex<AppState>>,
    ) -> Result<()> {
        let event_sender = events.sender();

        loop {
            // 先获取锁，绘制，释放锁
            {
                let mut state = state.lock().await;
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
                                // 处理键盘（在锁内，但 Enter 特殊处理）
                                let mut input_to_process: Option<String> = None;
                                {
                                    let mut state = state.lock().await;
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
                                                        state.append_user_message(&input);
                                                        needs_redraw = true;
                                                        input_to_process = Some(input);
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
                                } // 释放锁

                                // 如果有输入需要处理，克隆 Arc 并启动后台任务
                                if let Some(input) = input_to_process {
                                    let state_clone = Arc::clone(&state);
                                    let tx = event_sender.clone();
                                    tokio::spawn(async move {
                                        let mut state = state_clone.lock().await;
                                        state.process_input(&input, &tx).await;
                                    });
                                }
                            }
                            Event::Mouse(mouse) => {
                                let mut state = state.lock().await;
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
                            Event::ApiChunk(_) => {
                                // 内容已直接写入会话，这里不再处理
                            }
                            Event::ApiDone => {
                                let mut state = state.lock().await;
                                state.finish_stream();
                                needs_redraw = true;
                            }
                            Event::ApiError(err) => {
                                let mut state = state.lock().await;
                                state.show_error(err);
                                needs_redraw = true;
                            }
                            Event::SessionTitle(session_id, title) => {
                                let mut state = state.lock().await;
                                state.update_session_title(session_id, title);
                                needs_redraw = true;
                            }
                            _ => {}
                        }

                        if needs_redraw {
                            let mut state = state.lock().await;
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
