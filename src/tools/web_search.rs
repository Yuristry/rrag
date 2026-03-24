use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tracing::info;

/// 网络搜索参数
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchParams {
    /// 搜索查询
    pub query: String,
    /// 返回结果数量
    pub num_results: usize,
}

/// 网络搜索结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResult {
    pub title: String,
    pub snippet: String,
    pub url: String,
}

/// 网络搜索工具（使用 Tavily API）
pub struct WebSearchTool {
    api_key: String,
    base_url: String,
}

impl WebSearchTool {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            base_url: "https://api.tavily.com".to_string(),
        }
    }

    /// 执行网络搜索
    pub async fn search(&self, params: WebSearchParams) -> Result<Vec<WebSearchResult>> {
        info!("Executing web search for: {}", params.query);

        let client = reqwest::Client::new();
        let response = client
            .post(format!("{}/search", self.base_url))
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({
                "query": params.query,
                "api_key": self.api_key,
                "num_results": params.num_results,
            }))
            .send()
            .await
            .context("Failed to send request to Tavily API")?;

        if !response.status().is_success() {
            anyhow::bail!("Tavily API error: {}", response.status());
        }

        let json: serde_json::Value = response.json().await?;
        
        let results = json["results"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Invalid response format"))?
            .iter()
            .filter_map(|item| {
                Some(WebSearchResult {
                    title: item["title"].as_str()?.to_string(),
                    snippet: item["content"].as_str()?.to_string(),
                    url: item["url"].as_str()?.to_string(),
                })
            })
            .collect();

        Ok(results)
    }

    /// 格式化为字符串
    pub fn format_results(results: &[WebSearchResult]) -> String {
        results
            .iter()
            .map(|r| {
                format!(
                    "**{}**\n{}\nURL: {}",
                    r.title, r.snippet, r.url
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n---\n\n")
    }
}

/// Serper API 实现（备选方案）
pub struct SerperSearchTool {
    api_key: String,
}

impl SerperSearchTool {
    pub fn new(api_key: String) -> Self {
        Self { api_key }
    }

    pub async fn search(&self, params: WebSearchParams) -> Result<Vec<WebSearchResult>> {
        info!("Executing Serper search for: {}", params.query);

        let client = reqwest::Client::new();
        let response = client
            .post("https://google.serper.dev/search")
            .header("X-API-KEY", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({
                "q": params.query,
                "num": params.num_results,
            }))
            .send()
            .await
            .context("Failed to send request to Serper API")?;

        if !response.status().is_success() {
            anyhow::bail!("Serper API error: {}", response.status());
        }

        let json: serde_json::Value = response.json().await?;
        
        let results = json["organic"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .filter_map(|item| {
                Some(WebSearchResult {
                    title: item["title"].as_str()?.to_string(),
                    snippet: item["snippet"].as_str()?.to_string(),
                    url: item["link"].as_str()?.to_string(),
                })
            })
            .collect();

        Ok(results)
    }

    pub fn format_results(results: &[WebSearchResult]) -> String {
        results
            .iter()
            .map(|r| {
                format!(
                    "**{}**\n{}\nURL: {}",
                    r.title, r.snippet, r.url
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n---\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore] // 需要 API key
    async fn test_web_search_format() {
        let results = vec![
            WebSearchResult {
                title: "Test".to_string(),
                snippet: "Test snippet".to_string(),
                url: "https://example.com".to_string(),
            },
        ];
        let formatted = WebSearchTool::format_results(&results);
        assert!(formatted.contains("Test"));
    }
}
