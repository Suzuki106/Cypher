use serde_json::json;
use crate::tools::Tool;

pub fn web_search_tool() -> Tool {
    Tool::new(
        "web_search",
        "Search the web using Tavily API for up-to-date information. Provide a search query.",
        json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "The search query string"
                }
            },
            "required": ["query"]
        })
    )
}
