use anyhow::Result;
use ratatui::Terminal;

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
        mut state: AppState,
    ) -> Result<()> {
        let event_sender = events.sender();

        loop {
            // 仅在 Tick 或 Key 事件时重绘，避免频繁闪烁
            terminal.draw(|f| {
                ui::draw(f, &mut state);
            })?;

            tokio::select! {
                maybe_event = events.next() => {
                    if let Some(event) = maybe_event {
                        let mut needs_redraw = false;
                        match event {
                            Event::Key(key) => {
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
                                                state.select_session_by_index(state.session_selector_selected);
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
                                                    state.process_input(&input, &event_sender);
                                                }
                                                needs_redraw = true;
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
                                                // 按 End 恢复自动滚动到底部
                                                state.auto_scroll = true;
                                                needs_redraw = true;
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                            Event::Mouse(mouse) => {
                                // 处理鼠标滚轮：上滑停止自动滚动，下滑也停止，但可通过 End 恢复
                                match mouse.kind {
                                    crossterm::event::MouseEventKind::ScrollUp => {
                                        // 如果是自动滚动，先设置为当前底部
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
                                // 如果 auto_scroll 且正在流式，保持重绘
                                needs_redraw = true;
                            }
                            Event::ApiChunk(chunk) => {
                                state.append_stream_chunk(chunk);
                            }
                            Event::ApiDone => {
                                state.finish_stream();
                                needs_redraw = true;
                            }
                            Event::ApiError(err) => {
                                state.show_error(err);
                                needs_redraw = true;
                            }
                            Event::SessionTitle(session_id, title) => {
                                state.update_session_title(session_id, title);
                                needs_redraw = true;
                            }
                            _ => {}
                        }

                        if needs_redraw {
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
