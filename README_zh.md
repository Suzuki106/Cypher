# Cypher

一个基于 Rust、Ratatui 和 Tokio 构建的终端 AI 代理界面。它支持非流式聊天、终端命令执行、多会话管理、技能系统和思考模式。

## 导航

- [English README](./README.md)

## 功能特性

- 🚀 支持工具调用的非流式聊天
- 📁 多会话管理与持久化
- 🖥️ 内置终端命令执行（ReAct 循环）
- 📚 技能系统，支持扩展智能体知识
- 💭 思考模式（显示 `<think>...</think>` 区块）
- 📊 状态栏 Token 使用统计
- 🎨 默认主题（可通过配置自定义）


## 配置

Cypher 连接的是 OpenAI 兼容的 Chat Completions API,最重要的两个设置是 API 基地址(base_url)与 API 密钥(api_key)。

### base 与 api key 设置

- `base_url`:OpenAI 兼容 API 的根地址。请求会发送到 `{base_url}/chat/completions`(结尾的斜杠会被自动去除)。
- `api_key`:以 Bearer 令牌方式发送,即请求头 `Authorization: Bearer <key>`。

可通过三种途径设置(后列出的优先级更高):

1. 内置默认值:`base_url = "https://api.openai.com/v1"`,`api_key` 为空。
2. 配置文件(见下文)。
3. 以 `CYPHER_` 为前缀的环境变量,优先级最高,例如 `CYPHER_BASE_URL`、`CYPHER_API_KEY`。程序启动时会自动加载当前目录下的 `.env` 文件。

### 配置文件

首次运行会自动生成默认配置文件,位置如下:

- Linux:`~/.config/cypher/config.toml`
- macOS:`~/Library/Application Support/cypher/config.toml`
- Windows:`%APPDATA%\cypher\config.toml`

也可用 `--config <路径>` 指定自定义配置文件。示例:

```toml
base_url = "https://api.deepseek.com/v1"
api_key = "sk-xxxx"
model = "deepseek-chat"
max_tokens = 4096
temperature = 0.7
timeout_secs = 120
```

使用本地模型(如 Ollama)时,可设 `base_url = "http://localhost:11434/v1"`,`api_key` 留空或填任意占位符。需要调试日志可运行 `cypher --config /path/to/config.toml --verbose`。


## 安装

```bash
cargo install --path .

### Web 搜索(Tavily API)

Cypher 的 `web_search` 工具使用 [Tavily](https://tavily.com) 搜索 API。启用方式有两种:

1. 在配置文件中设置:

   ```toml
   tavily_api_key = "tvly-xxxx"
   ```

2. 设置环境变量(优先级最高,也支持 `.env` 文件):

   ```bash
   CYPHER_TAVILY_API_KEY=tvly-xxxx
   ```

可在 https://app.tavily.com 免费申请 API key。未配置 key 时,`web_search` 工具会返回错误并提示你进行配置。
