use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::Value;

use crate::config::Config;
use crate::api::types::{ChatRequest, Message};

pub async fn chat(config: &Config, messages: Vec<Message>) -> Result<String> {
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(config.timeout_secs))
        .build()?;

    let request = ChatRequest {
        model: config.model.clone(),
        messages,
        max_tokens: config.max_tokens,
        temperature: config.temperature,
        stream: false, // 非流式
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
    let content = data
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|choice| choice.get("message"))
        .and_then(|msg| msg.get("content"))
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
        .unwrap_or_default();

    Ok(content)
}

pub async fn generate_session_title(
    config: &Config,
    messages: Vec<Message>,
) -> Result<String> {
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(config.timeout_secs))
        .build()?;

    let request = ChatRequest {
        model: config.model.clone(),
        messages,
        max_tokens: 50,
        temperature: 0.3,
        stream: false,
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
