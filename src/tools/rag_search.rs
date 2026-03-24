use crate::schema::{SearchResult, StepType};
use crate::rag::store::VectorStore;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::info;

/// RAG 检索工具定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagSearchParams {
    /// 搜索查询
    pub query: String,
    /// 返回结果数量
    pub top_k: usize,
    /// 是否使用混合搜索
    pub use_hybrid: bool,
}

/// 嵌入器类型枚举（避免 dyn trait 问题）
pub enum Embedder {
    OpenAi(OpenAiEmbedder),
    Local(LocalEmbedder),
}

impl Embedder {
    pub async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        match self {
            Self::OpenAi(embedder) => embedder.embed(text).await,
            Self::Local(embedder) => embedder.embed(text).await,
        }
    }
}

/// RAG 检索工具
pub struct RagSearchTool {
    store: Arc<Mutex<VectorStore>>,
    embedder: Embedder,
}

impl RagSearchTool {
    pub fn new(store: Arc<Mutex<VectorStore>>, embedder: Embedder) -> Self {
        Self { store, embedder }
    }

    /// 执行向量检索
    pub async fn search(&self, params: RagSearchParams) -> Result<Vec<SearchResult>> {
        info!("Executing RAG search for: {}", params.query);

        // 生成查询向量
        let embedding = self.embedder.embed(&params.query).await?;

        let mut store = self.store.lock().await;

        if params.use_hybrid {
            store.hybrid_search(embedding, &params.query, params.top_k).await
        } else {
            store.search(embedding, params.top_k).await
        }
    }

    /// 格式化为字符串输出
    pub fn format_results(results: &[SearchResult]) -> String {
        results
            .iter()
            .map(|r| format!("[Score: {:.3}] Source: {}\nContent: {}", r.score, r.source, r.content))
            .collect::<Vec<_>>()
            .join("\n\n---\n\n")
    }
}

/// OpenAI 嵌入器实现
pub struct OpenAiEmbedder {
    api_key: String,
    model: String,
}

impl OpenAiEmbedder {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            model: "text-embedding-ada-002".to_string(),
        }
    }

    pub fn with_model(mut self, model: String) -> Self {
        self.model = model;
        self
    }

    pub async fn embed(&self, text: &str) -> Result<Vec<f32>> {
        // 调用 OpenAI Embedding API
        let client = reqwest::Client::new();
        let response = client
            .post("https://api.openai.com/v1/embeddings")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&serde_json::json!({
                "model": self.model,
                "input": text,
            }))
            .send()
            .await?;

        if !response.status().is_success() {
            anyhow::bail!("OpenAI API error: {}", response.status());
        }

        let json: serde_json::Value = response.json().await?;
        let embedding = json["data"][0]["embedding"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Invalid embedding format"))?
            .iter()
            .filter_map(|v| v.as_f64().map(|f| f as f32))
            .collect();

        Ok(embedding)
    }
}

/// 本地嵌入器（占位实现）
pub struct LocalEmbedder;

impl LocalEmbedder {
    pub fn new() -> Self {
        Self
    }

    pub async fn embed(&self, _text: &str) -> Result<Vec<f32>> {
        // TODO: 实现本地 embedding 模型
        anyhow::bail!("Local embedder not implemented yet")
    }
}

impl Default for LocalEmbedder {
    fn default() -> Self {
        Self::new()
    }
}

/// 从 StepType 提取搜索参数
pub fn extract_search_params(step_type: &StepType) -> Option<RagSearchParams> {
    match step_type {
        StepType::VectorSearch { query, top_k } => Some(RagSearchParams {
            query: query.clone(),
            top_k: *top_k,
            use_hybrid: false,
        }),
        StepType::KeywordSearch { query, top_k } => Some(RagSearchParams {
            query: query.clone(),
            top_k: *top_k,
            use_hybrid: true,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_search_params() {
        let step_type = StepType::VectorSearch {
            query: "test".to_string(),
            top_k: 5,
        };
        let params = extract_search_params(&step_type);
        assert!(params.is_some());
        let params = params.unwrap();
        assert_eq!(params.query, "test");
        assert_eq!(params.top_k, 5);
    }
}
