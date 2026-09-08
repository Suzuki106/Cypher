use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

use crate::api::types::{ChatRequest, Message, ToolDefinition, ToolDefinitionFunction, ToolCall, ToolCallFunction, ChatResult, Usage};
use crate::config::Config;

/// 非流式聊天（生成回复和工具调用）
pub async fn chat(config: &Config, messages: Vec<Message>) -> Result<ChatResult> {
    let client = Client::builder()
        .timeout(Duration::from_secs(config.timeout_secs))
        .build()?;

    let tools = if !config.tools.is_empty() {
        Some(config.tools.iter().map(|t| ToolDefinition {
            r#type: "function".to_string(),
            function: ToolDefinitionFunction {
                name: t.name.clone(),
                description: t.description.clone(),
                parameters: t.parameters.clone(),
            },
        }).collect())
    } else {
        None
    };

    let request = ChatRequest {
        model: config.model.clone(),
        messages,
        max_tokens: config.max_tokens,
        temperature: config.temperature,
        stream: false,
        tools,
    };

    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));

    let resp = client
        .post(&url)
        .bearer_auth(&config.api_key)
        .json(&request)
        .send()
        .await
        .context("Failed to send API request")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(anyhow::anyhow!("API error {}: {}", status, text));
    }

    let data: Value = resp.json().await.context("Failed to parse response")?;
    let msg = data
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|choice| choice.get("message"))
        .cloned()
        .unwrap_or_default();

    let content = msg
        .get("content")
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_string();

    let tool_calls = msg
        .get("tool_calls")
        .and_then(|tc| tc.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.to_string();
                    let r#type = item.get("type")?.as_str()?.to_string();
                    let function = item.get("function")?;
                    let name = function.get("name")?.as_str()?.to_string();
                    let arguments = function.get("arguments").cloned().unwrap_or(Value::Null);
                    Some(ToolCall {
                        id,
                        r#type,
                        function: ToolCallFunction { name, arguments },
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    // 解析 token 用量（兼容缺失情况）
    let usage = data.get("usage").and_then(|u| {
        serde_json::from_value::<Usage>(u.clone()).ok()
    }).unwrap_or_default();

    Ok(ChatResult { content, tool_calls, usage })
}

/// 生成会话标题（非流式）
pub async fn generate_session_title(config: &Config, messages: Vec<Message>) -> Result<String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(config.timeout_secs))
        .build()?;

    let request = ChatRequest {
        model: config.model.clone(),
        messages,
        max_tokens: 50,
        temperature: 0.3,
        stream: false,
        tools: None,
    };

    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));

    let resp = client
        .post(&url)
        .bearer_auth(&config.api_key)
        .json(&request)
        .send()
        .await
        .context("Failed to send title generation request")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(anyhow::anyhow!("API error {}: {}", status, text));
    }

    let data: Value = resp.json().await.context("Failed to parse response")?;
    let title = data
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|choice| choice.get("message"))
        .and_then(|msg| msg.get("content"))
        .and_then(|c| c.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "New Chat".to_string());

    Ok(title)
}
