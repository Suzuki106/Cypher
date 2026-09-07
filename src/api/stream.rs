use serde_json::Value;

pub fn parse_stream_chunk(data: &str) -> Option<String> {
    let value: Value = serde_json::from_str(data).ok()?;
    if let Some(choices) = value.get("choices") {
        if let Some(first) = choices.get(0) {
            if let Some(delta) = first.get("delta") {
                if let Some(content) = delta.get("content").and_then(|c| c.as_str()) {
                    return Some(content.to_string());
                }
            }
        }
    }
    None
}
