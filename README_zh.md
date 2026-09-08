# Cypher

一个功能丰富的终端用户界面，用于与 AI 代理交互。基于 Rust、Ratatui 和 Tokio 构建。支持流式响应、多会话管理、命令面板、历史记录、终端工具、技能系统、Token 统计等功能。

## 功能特性

- 🚀 异步流式 API 调用
- 📁 多会话管理与持久化
- ⌨️ 命令系统（输入 `/help` 查看命令）
- 📜 带时间戳的可滚动聊天历史
- 📊 状态栏 Token 使用统计
- 🖥️ 内置终端命令执行工具（ReAct 循环）
- 📚 技能系统，支持扩展智能体知识
- 🎨 自定义颜色主题
- 🔒 API 密钥安全存储（计划集成系统密钥环）
- 📦 单一二进制文件，零运行时依赖

## 安装

```bash
cargo install --path .
```

## 配置

首次运行时，应用会要求输入 `base_url` 和 `api_key`。这些信息将保存在 `~/.config/cypher/config.toml`（或平台对应的配置目录）。

您也可以设置环境变量：

```bash
export CYPHER_BASE_URL="https://api.example.com"
export CYPHER_API_KEY="sk-..."
```

## 使用

```bash
cypher
```

### 快捷键

| 按键 | 动作 |
|-----|--------|
| `Enter` | 发送消息 / 执行命令 |
| `Shift+Enter` | 在输入中插入换行 |
| `Ctrl+C` | 退出 |
| `Ctrl+L` | 清空聊天 |
| `Ctrl+N` | 新建会话 |
| `Ctrl+P` | 上一个会话 |
| `Ctrl+S` | 保存会话到文件 |
| `Up/Down` | 浏览输入历史 |
| `PageUp/PageDown` | 滚动聊天 |
| `Tab` | 自动补全命令 |

## 许可证

MIT