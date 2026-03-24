use crate::schema::SearchResult;
use crate::rag::loader::DocumentChunk;
use anyhow::Result;
use std::collections::HashMap;
use tracing::{info, warn};

/// 向量存储配置
#[derive(Debug, Clone)]
pub struct StoreConfig {
    pub host: String,
    pub port: u16,
    pub collection_name: String,
    pub vector_size: usize,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            host: std::env::var("QDRANT_HOST").unwrap_or_else(|_| "localhost".to_string()),
            port: std::env::var("QDRANT_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(6334),
            collection_name: "documents".to_string(),
            vector_size: 1536, // OpenAI embedding 维度
        }
    }
}

/// 内存中的向量存储（用于测试和简单场景）
pub struct InMemoryVectorStore {
    chunks: Vec<DocumentChunk>,
    embeddings: HashMap<String, Vec<f32>>,
}

impl InMemoryVectorStore {
    pub fn new() -> Self {
        Self {
            chunks: Vec::new(),
            embeddings: HashMap::new(),
        }
    }

    /// 添加文档块
    pub fn add_chunks(&mut self, chunks: Vec<DocumentChunk>, embeddings: Vec<Vec<f32>>) {
        for (chunk, embedding) in chunks.into_iter().zip(embeddings.into_iter()) {
            let id = format!("{}_{}", chunk.metadata.source, chunk.metadata.chunk_index);
            self.embeddings.insert(id, embedding);
            self.chunks.push(chunk);
        }
        info!("Added {} chunks to in-memory store", self.embeddings.len());
    }

    /// 简单的余弦相似度搜索
    pub fn search(&self, query_embedding: &[f32], top_k: usize) -> Vec<SearchResult> {
        let mut scores: Vec<(usize, f32)> = self
            .chunks
            .iter()
            .enumerate()
            .filter_map(|(i, chunk)| {
                let id = format!("{}_{}", chunk.metadata.source, chunk.metadata.chunk_index);
                self.embeddings.get(&id).map(|embedding| {
                    let score = cosine_similarity(query_embedding, embedding);
                    (i, score)
                })
            })
            .collect();

        // 按分数降序排序
        scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        // 返回前 top_k 个结果
        scores
            .into_iter()
            .take(top_k)
            .map(|(i, score)| {
                let chunk = &self.chunks[i];
                let mut metadata = HashMap::new();
                metadata.insert("source".to_string(), chunk.metadata.source.clone());

                SearchResult {
                    content: chunk.content.clone(),
                    source: chunk.metadata.source.clone(),
                    score,
                    metadata,
                }
            })
            .collect()
    }

    /// 关键词搜索（简单实现）
    pub fn keyword_search(&self, query: &str, top_k: usize) -> Vec<SearchResult> {
        let query_lower = query.to_lowercase();
        
        let mut results: Vec<(usize, usize)> = self
            .chunks
            .iter()
            .enumerate()
            .filter_map(|(i, chunk)| {
                let content_lower = chunk.content.to_lowercase();
                let matches = query_lower
                    .split_whitespace()
                    .filter(|word| !word.is_empty() && content_lower.contains(word))
                    .count();
                
                if matches > 0 {
                    Some((i, matches))
                } else {
                    None
                }
            })
            .collect();

        // 按匹配数排序
        results.sort_by(|a, b| b.1.cmp(&a.1));

        results
            .into_iter()
            .take(top_k)
            .map(|(i, _score)| {
                let chunk = &self.chunks[i];
                let mut metadata = HashMap::new();
                metadata.insert("source".to_string(), chunk.metadata.source.clone());

                SearchResult {
                    content: chunk.content.clone(),
                    source: chunk.metadata.source.clone(),
                    score: _score as f32,
                    metadata,
                }
            })
            .collect()
    }
}

impl Default for InMemoryVectorStore {
    fn default() -> Self {
        Self::new()
    }
}

/// 计算余弦相似度
fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }

    let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }

    dot_product / (norm_a * norm_b)
}

/// 向量存储枚举（支持多种后端）
pub enum VectorStore {
    InMemory(InMemoryVectorStore),
    #[allow(dead_code)]
    Qdrant(QdrantVectorStore),
}

/// Qdrant 向量存储（占位实现）
pub struct QdrantVectorStore {
    _config: StoreConfig,
}

impl VectorStore {
    /// 创建内存向量存储
    pub fn in_memory() -> Self {
        Self::InMemory(InMemoryVectorStore::new())
    }

    /// 创建 Qdrant 向量存储（需要 Qdrant 服务）
    #[allow(dead_code)]
    pub fn qdrant(config: StoreConfig) -> Self {
        Self::Qdrant(QdrantVectorStore { _config: config })
    }

    /// 添加文档块
    pub async fn add_chunks(&mut self, chunks: Vec<DocumentChunk>, embeddings: Vec<Vec<f32>>) -> Result<()> {
        match self {
            Self::InMemory(store) => {
                store.add_chunks(chunks, embeddings);
                Ok(())
            }
            Self::Qdrant(_) => {
                // TODO: 实现 Qdrant 添加
                warn!("Qdrant storage not fully implemented");
                Ok(())
            }
        }
    }

    /// 向量相似度搜索
    pub async fn search(&mut self, query_embedding: Vec<f32>, top_k: usize) -> Result<Vec<SearchResult>> {
        match self {
            Self::InMemory(store) => Ok(store.search(&query_embedding, top_k)),
            Self::Qdrant(_) => {
                // TODO: 实现 Qdrant 搜索
                warn!("Qdrant search not fully implemented");
                Ok(Vec::new())
            }
        }
    }

    /// 混合搜索
    pub async fn hybrid_search(
        &mut self,
        query_embedding: Vec<f32>,
        keyword_query: &str,
        top_k: usize,
    ) -> Result<Vec<SearchResult>> {
        match self {
            Self::InMemory(store) => {
                let vector_results = store.search(&query_embedding, top_k);
                let keyword_results = store.keyword_search(keyword_query, top_k);

                // 合并结果
                let mut merged = Vec::new();
                let mut seen = std::collections::HashSet::new();

                for result in vector_results {
                    if seen.insert(result.source.clone()) {
                        merged.push(result);
                    }
                }

                for result in keyword_results {
                    if seen.insert(result.source.clone()) {
                        merged.push(result);
                    }
                }

                merged.truncate(top_k);
                Ok(merged)
            }
            Self::Qdrant(_) => {
                warn!("Hybrid search not implemented for Qdrant");
                Ok(Vec::new())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rag::loader::{ChunkMetadata, DocumentType};

    #[test]
    fn test_cosine_similarity() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        assert!((cosine_similarity(&a, &b) - 1.0).abs() < 0.001);

        let c = vec![0.0, 1.0, 0.0];
        assert!(cosine_similarity(&a, &c).abs() < 0.001);
    }

    #[test]
    fn test_in_memory_search() {
        let mut store = InMemoryVectorStore::new();
        
        // 添加测试数据
        let chunks = vec![
            DocumentChunk {
                content: "Rust is a systems programming language".to_string(),
                metadata: ChunkMetadata {
                    source: "test.md".to_string(),
                    chunk_index: 0,
                    total_chunks: 1,
                    doc_type: DocumentType::Text,
                    extra: HashMap::new(),
                },
            },
        ];
        
        let embeddings = vec![vec![1.0, 0.0, 0.0]];
        store.add_chunks(chunks, embeddings);

        // 搜索
        let query = vec![1.0, 0.0, 0.0];
        let results = store.search(&query, 5);
        
        assert_eq!(results.len(), 1);
        assert!(results[0].score > 0.9);
    }
}
