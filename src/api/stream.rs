use serde_json::Value;

/// 流式 chunk 中可能包含的内容片段和工具调用增量
#[derive(Debug, Clone)]
pub struct StreamChunk {
    pub content: Option<String>,
    /// 工具调用增量（累积使用）
    pub tool_calls: Option<Vec<ToolCallDelta>>,
}

/// 工具调用增量（流式）
#[derive(Debug, Clone)]
pub struct ToolCallDelta {
    pub index: usize,
    pub id: Option<String>,
    pub name: Option<String>,
    pub arguments: Option<String>,
}

/// 解析 SSE 的 `data: ` 行，返回 `StreamChunk`
pub fn parse_stream_data(data: &str) -> Option<StreamChunk> {
    let value: Value = serde_json::from_str(data).ok()?;
    let choices = value.get("choices")?.as_array()?;
    let choice = choices.first()?;
    let delta = choice.get("delta")?;

    let content = delta
        .get("content")
        .and_then(|c| c.as_str())
        .map(|s| s.to_string());

    let tool_calls = delta.get("tool_calls").and_then(|tc| tc.as_array()).map(|arr| {
        arr.iter()
            .filter_map(|item| {
                let index = item.get("index")?.as_u64()? as usize;
                let id = item
                    .get("id")
                    .and_then(|i| i.as_str())
                    .map(|s| s.to_string());
                let function = item.get("function")?;
                let name = function
                    .get("name")
                    .and_then(|n| n.as_str())
                    .map(|s| s.to_string());
                let arguments = function
                    .get("arguments")
                    .and_then(|a| a.as_str())
                    .map(|s| s.to_string());
                Some(ToolCallDelta {
                    index,
                    id,
                    name,
                    arguments,
                })
            })
            .collect::<Vec<_>>()
    });

    Some(StreamChunk { content, tool_calls })
}

/// 辅助函数：从一段可能包含多个 SSE 行的原始数据中提取内容
pub fn parse_sse_data(raw: &str) -> Option<String> {
    let data = raw.strip_prefix("data: ")?;
    let chunk = parse_stream_data(data)?;
    chunk.content
}
