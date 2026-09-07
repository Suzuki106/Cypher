use std::collections::VecDeque;
use std::path::PathBuf;

use anyhow::Result;

pub struct CommandHistory {
    entries: VecDeque<String>,
    max_size: usize,
    file_path: Option<PathBuf>,
}

impl CommandHistory {
    pub fn new(max_size: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_size),
            max_size,
            file_path: None,
        }
    }

    pub fn load_from_file(path: PathBuf, max_size: usize) -> Result<Self> {
        let content = std::fs::read_to_string(&path)?;
        let entries: VecDeque<String> = content.lines().map(|s| s.to_string()).collect();
        Ok(Self {
            entries,
            max_size,
            file_path: Some(path),
        })
    }

    pub fn push(&mut self, cmd: String) {
        if self.entries.len() == self.max_size {
            self.entries.pop_front();
        }
        self.entries.push_back(cmd);
        self.save();
    }

    pub fn iter(&self) -> impl Iterator<Item = &String> {
        self.entries.iter()
    }

    fn save(&self) {
        if let Some(path) = &self.file_path {
            let content = self.entries.iter().cloned().collect::<Vec<_>>().join("\n");
            std::fs::write(path, content).ok();
        }
    }
}
