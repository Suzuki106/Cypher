use serde::{Deserialize, Serialize};

/// 定义 AI 后端的状态机
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentState {
    /// 空闲，等待用户输入
    Idle,
    /// 启动中，正在加载配置、Skill、MCP 等
    Loading,
    /// AI 正在流式生成回复
    Generating,
    /// AI 正在等待工具执行结果
    WaitingForTool,
    /// 用户中断（Ctrl+C）
    Interrupted,
    /// 发生错误
    Error,
}

impl Default for AgentState {
    fn default() -> Self {
        AgentState::Idle
    }
}

impl AgentState {
    /// 返回用于 Status 栏显示的文字
    pub fn label(&self) -> String {
        match self {
            AgentState::Idle => "空闲".to_string(),
            AgentState::Loading => "启动中...".to_string(),
            AgentState::Generating => "AI 正在输入...".to_string(),
            AgentState::WaitingForTool => "AI 等待工具响应...".to_string(),
            AgentState::Interrupted => "已中断".to_string(),
            AgentState::Error => "错误".to_string(),
        }
    }

    /// 是否为空闲状态（可接受新输入）
    pub fn is_idle(&self) -> bool {
        *self == AgentState::Idle
    }
}
