# Agent TUI

A feature-rich terminal user interface for interacting with AI agents. Built with Rust, Ratatui, and Tokio. Supports streaming responses, multi-session management, command palette, history, and more.

## Features

- 🚀 Asynchronous streaming API calls
- 📁 Multiple conversation sessions with persistence
- ⌨️ Command system (type `/help` for commands)
- 📜 Scrollable chat history with timestamps
- 📊 Token usage statistics in status bar
- 🎨 Themed with custom color palette
- 🔒 API key stored securely (optional OS keyring integration planned)
- 📦 Single binary, zero runtime dependencies

## Installation

```bash
cargo install --path .
```

## Configuration

On first run, the app will ask for `base_url` and `api_key`. These are saved to `~/.config/agent_tui/config.toml` (or platform-specific config dir).

You can also set environment variables:

```bash
export AGENT_TUI_BASE_URL="https://api.example.com"
export AGENT_TUI_API_KEY="sk-..."
```

## Usage

```bash
agent_tui
```

### Key Bindings

| Key | Action |
|-----|--------|
| `Enter` | Send message / execute command |
| `Shift+Enter` | Insert newline in input |
| `Ctrl+C` | Quit |
| `Ctrl+L` | Clear chat |
| `Ctrl+N` | New session |
| `Ctrl+P` | Previous session |
| `Ctrl+S` | Save session to file |
| `Up/Down` | Navigate input history |
| `PageUp/PageDown` | Scroll chat |
| `Tab` | Autocomplete command |

## License

MIT
