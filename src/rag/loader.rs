use anyhow::{Context, Result};
use std::fs;
use std::path::Path;
use tracing::info;

/// 文档类型
#[derive(Debug, Clone)]
pub enum DocumentType {
    Text,
    Markdown,
    Pdf,
}

/// 文档块（分片后的文本）
#[derive(Debug, Clone)]
pub struct DocumentChunk {
    pub content: String,
    pub metadata: ChunkMetadata,
}

/// 块元数据
#[derive(Debug, Clone)]
pub struct ChunkMetadata {
    pub source: String,
    pub chunk_index: usize,
    pub total_chunks: usize,
    pub doc_type: DocumentType,
    pub extra: std::collections::HashMap<String, String>,
}

/// 文档加载器
pub struct DocumentLoader {
    chunks: Vec<DocumentChunk>,
}

impl DocumentLoader {
    pub fn new() -> Self {
        Self {
            chunks: Vec::new(),
        }
    }

    /// 从文件加载文档
    pub fn load_file<P: AsRef<Path>>(&mut self, path: P, doc_type: DocumentType) -> Result<()> {
        let path = path.as_ref();
        info!("Loading document from: {:?}", path);

        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read file: {:?}", path))?;

        self.load_content(content, path.to_string_lossy().to_string(), doc_type)?;
        Ok(())
    }

    /// 从字符串加载内容
    pub fn load_content(
        &mut self,
        content: String,
        source: String,
        doc_type: DocumentType,
    ) -> Result<()> {
        let chunks = match doc_type {
            DocumentType::Text => self.chunk_text(&content, 500, 50),
            DocumentType::Markdown => self.chunk_markdown(&content, 500, 50),
            DocumentType::Pdf => self.chunk_text(&content, 500, 50), // PDF 需额外处理
        };

        let total = chunks.len();
        for (i, chunk) in chunks.into_iter().enumerate() {
            self.chunks.push(DocumentChunk {
                content: chunk,
                metadata: ChunkMetadata {
                    source: source.clone(),
                    chunk_index: i,
                    total_chunks: total,
                    doc_type: doc_type.clone(),
                    extra: std::collections::HashMap::new(),
                },
            });
        }

        info!("Loaded {} chunks from {}", total, source);
        Ok(())
    }

    /// 文本分块（简单按字符数）
    fn chunk_text(&self, text: &str, chunk_size: usize, overlap: usize) -> Vec<String> {
        let mut chunks = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        
        if chars.is_empty() {
            return chunks;
        }

        let mut start = 0;
        while start < chars.len() {
            let end = (start + chunk_size).min(chars.len());
            let chunk: String = chars[start..end].iter().collect();
            
            if !chunk.trim().is_empty() {
                chunks.push(chunk);
            }
            
            start += chunk_size - overlap;
        }

        chunks
    }

    /// Markdown 分块（尝试按段落分）
    fn chunk_markdown(&self, content: &str, chunk_size: usize, overlap: usize) -> Vec<String> {
        // 简单实现：按段落分割后合并成适当大小的块
        let paragraphs: Vec<&str> = content.split("\n\n").collect();
        let mut chunks = Vec::new();
        let mut current_chunk = String::new();

        for para in paragraphs {
            if current_chunk.len() + para.len() > chunk_size && !current_chunk.is_empty() {
                chunks.push(current_chunk.clone());
                // 保留重叠部分
                let overlap_start = current_chunk.len().saturating_sub(overlap);
                current_chunk = current_chunk[overlap_start..].to_string();
            }
            if !para.trim().is_empty() {
                if !current_chunk.is_empty() {
                    current_chunk.push_str("\n\n");
                }
                current_chunk.push_str(para);
            }
        }

        if !current_chunk.is_empty() {
            chunks.push(current_chunk);
        }

        chunks
    }

    /// 获取所有块
    pub fn get_chunks(&self) -> &[DocumentChunk] {
        &self.chunks
    }

    /// 清空已加载的块
    pub fn clear(&mut self) {
        self.chunks.clear();
    }
}

impl Default for DocumentLoader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_text() {
        let loader = DocumentLoader::new();
        let text = "This is a test. ".repeat(20);
        let chunks = loader.chunk_text(&text, 50, 10);
        assert!(!chunks.is_empty());
        assert!(chunks.len() > 1);
    }
}
