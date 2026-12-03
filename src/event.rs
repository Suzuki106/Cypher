use std::time::Duration;

use crossterm::event::{self, Event as CrosstermEvent, KeyEvent, MouseEvent};
use futures::{FutureExt, StreamExt};
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Debug)]
pub enum Event {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Tick,
    ApiChunk(String),
    ApiDone,
    ApiError(String),
    Resize(u16, u16),
    SessionTitle(Uuid, String),
    StartMcp(String),
    McpStarted(String, Result<(), String>),
}

pub struct EventHandler {
    rx: mpsc::UnboundedReceiver<Event>,
    tx: mpsc::UnboundedSender<Event>,
    tick_rate: Duration,
}

impl EventHandler {
    pub fn new(tick_rate_ms: u64) -> Self {
        let tick_rate = Duration::from_millis(tick_rate_ms);
        let (tx, rx) = mpsc::unbounded_channel();
        let tx_clone = tx.clone();
        tokio::spawn(async move {
            let mut reader = event::EventStream::new();
            let mut ticker = tokio::time::interval(tick_rate);
            loop {
                let tick_delay = ticker.tick();
                let crossterm_event = reader.next().fuse();
                tokio::select! {
                    maybe_event = crossterm_event => {
                        match maybe_event {
                            Some(Ok(evt)) => {
                                let _ = tx_clone.send(map_crossterm_event(evt));
                            }
                            Some(Err(_)) => {}
                            None => break,
                        }
                    }
                    _ = tick_delay => {
                        let _ = tx_clone.send(Event::Tick);
                    }
                }
            }
        });
        Self { rx, tx, tick_rate }
    }

    pub async fn next(&mut self) -> Option<Event> {
        self.rx.recv().await
    }

    pub fn sender(&self) -> mpsc::UnboundedSender<Event> {
        self.tx.clone()
    }
}

fn map_crossterm_event(evt: CrosstermEvent) -> Event {
    match evt {
        CrosstermEvent::Key(key) => Event::Key(key),
        CrosstermEvent::Mouse(mouse) => Event::Mouse(mouse),
        CrosstermEvent::Resize(x, y) => Event::Resize(x, y),
        _ => Event::Tick,
    }
}
