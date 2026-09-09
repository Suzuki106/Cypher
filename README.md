# Cypher

A terminal-based AI agent interface built with Rust, Ratatui, and Tokio. It supports non-streaming chat, terminal command execution, multi-session management, skill system, and thought mode.

## Navigation

- [中文版 README](./README_zh.md)

## Features

- 🚀 Non-streaming chat with tool calling
- 📁 Multi-session management with persistence
- 🖥️ Built-in terminal command execution (ReAct loop)
- 📚 Skill system for extensible agent knowledge
- 💭 Thought mode (displays `<think>...</think>` block)
- 📊 Token usage statistics in status bar
- 🎨 Default theme (customizable via config)


## Configuration

Cypher talks to an OpenAI-compatible Chat Completions API. The two most important
settings are the API base URL and the API key.

### Base URL and API key

- `base_url`: the root of the OpenAI-compatible API. Cypher requests
  `{base_url}/chat/completions` (a trailing slash is stripped).
- `api_key`: sent as a Bearer token (`Authorization: Bearer <key>`).

They can be set in three ways (later sources override earlier ones):

1. Built-in defaults: `base_url = "https://api.openai.com/v1"`, `api_key` is empty.
2. Config file (see below).
3. Environment variables prefixed with `CYPHER_` take highest priority, e.g.
   `CYPHER_BASE_URL`, `CYPHER_API_KEY`. A `.env` file in the current directory is
   loaded automatically on startup.

### Config file

On first run Cypher generates a default config file at:

- Linux: `~/.config/cypher/config.toml`
- macOS: `~/Library/Application Support/cypher/config.toml`
- Windows: `%APPDATA%\cypher\config.toml`

Or point to your own file with `--config <path>`. Example:

```toml
base_url = "https://api.deepseek.com/v1"
api_key = "sk-xxxx"
model = "deepseek-chat"
max_tokens = 4096
temperature = 0.7
timeout_secs = 120
```

For a local model (e.g. Ollama) use `base_url = "http://localhost:11434/v1"` and
leave `api_key` empty or use any placeholder. Run
`cypher --config /path/to/config.toml --verbose` to enable debug logging.


## Installation

```bash
cargo install --path .

### Web Search (Tavily API)

Cypher's `web_search` tool uses the [Tavily](https://tavily.com) search API. To enable
it, set your Tavily API key in one of two ways:

1. Config file:

   ```toml
   tavily_api_key = "tvly-xxxx"
   ```

2. Environment variable (highest priority, also works via `.env`):

   ```bash
   CYPHER_TAVILY_API_KEY=tvly-xxxx
   ```

Get a free API key at https://app.tavily.com. Without a key, the `web_search` tool
returns an error telling you to configure it.
