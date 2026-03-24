mod agent;
mod rag;
mod schema;
mod tools;

use anyhow::{Context, Result};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, error, Level};
use tracing_subscriber::FmtSubscriber;

use agent::{Planner, Executor, PlannerConfig, ExecutorConfig};
use rag::{DocumentLoader, VectorStore, DocumentType};
use tools::{RagSearchTool, WebSearchTool, Embedder};

/// RAG 应用配置
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub openai_api_key: String,
    pub enable_web_search: bool,
    pub tavily_api_key: Option<String>,
}

impl AppConfig {
    pub fn from_env() -> Result<Self> {
        // 尝试加载 .env 文件
        let _ = dotenvy::dotenv();

        Ok(Self {
            openai_api_key: std::env::var("OPENAI_API_KEY")
                .context("OPENAI_API_KEY not set")?,
            enable_web_search: std::env::var("ENABLE_WEB_SEARCH")
                .ok()
                .map(|v| v == "true")
                .unwrap_or(false),
            tavily_api_key: std::env::var("TAVILY_API_KEY").ok(),
        })
    }
}

/// RAG 应用主结构
pub struct RagApp {
    #[allow(dead_code)]
    config: AppConfig,
    vector_store: Arc<Mutex<VectorStore>>,
    planner: Planner,
    executor: Executor,
}

impl RagApp {
    /// 创建新的 RAG 应用实例
    pub async fn new(config: AppConfig) -> Result<Self> {
        info!("Initializing RAG application...");

        // 初始化向量存储（使用内存存储）
        let vector_store = Arc::new(Mutex::new(VectorStore::in_memory()));

        // 创建嵌入器
        let embedder = Embedder::OpenAi(tools::OpenAiEmbedder::new(config.openai_api_key.clone()));

        // 创建 RAG 检索工具
        let rag_tool = Arc::new(RagSearchTool::new(vector_store.clone(), embedder));

        // 创建网络搜索工具（可选）
        let web_tool = if config.enable_web_search && config.tavily_api_key.is_some() {
            Some(Arc::new(WebSearchTool::new(config.tavily_api_key.clone().unwrap())))
        } else {
            None
        };

        // 创建规划器和执行器
        let planner = Planner::new(PlannerConfig::default());
        let executor = Executor::new(
            Some(rag_tool),
            web_tool,
            ExecutorConfig::default(),
        );

        Ok(Self {
            config,
            vector_store,
            planner,
            executor,
        })
    }

    /// 加载文档到向量存储
    pub async fn load_documents<P: AsRef<std::path::Path>>(
        &mut self,
        paths: Vec<P>,
        doc_type: DocumentType,
    ) -> Result<()> {
        let mut loader = DocumentLoader::new();

        for path in paths {
            loader.load_file(path, doc_type.clone())?;
        }

        let chunks = loader.get_chunks().to_vec();
        info!("Loaded {} chunks", chunks.len());

        // TODO: 生成 embeddings 并添加到向量存储
        // 这里需要调用 embedding API
        
        Ok(())
    }

    /// 处理用户查询（Plan-and-Execute 模式）
    pub async fn query(&self, query: &str) -> Result<String> {
        info!("Processing query: {}", query);

        // 阶段 1: 规划
        info!("Phase 1: Planning");
        let mut plan = self.planner.create_plan(query).await?;
        info!("Plan created with {} steps", plan.steps.len());

        if self.config.enable_web_search {
            info!("Web search is enabled");
        }

        // 阶段 2: 执行
        info!("Phase 2: Execution");
        self.executor.execute_plan(&mut plan).await?;

        // 检查是否需要重新规划
        if plan.status == schema::PlanStatus::Replanning {
            info!("Replanning required");
            let new_plan = self.planner.replan(query, &plan).await?;
            let mut replan = Plan::from(new_plan);
            self.executor.execute_plan(&mut replan).await?;
        }

        // 返回最终答案
        match &plan.final_answer {
            Some(answer) => {
                info!("Query completed successfully");
                Ok(answer.clone())
            }
            None => {
                error!("No final answer generated");
                Ok("未能生成答案，请检查执行日志".to_string())
            }
        }
    }

    /// 运行交互式会话
    pub async fn run_interactive(&mut self) -> Result<()> {
        println!("RAG Assistant (Plan-and-Execute Mode)");
        println!("Input 'quit' or 'exit' to exit");
        println!("---");

        loop {
            print!("\n> ");
            use std::io::{self, Write};
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            let input = input.trim();

            if input.is_empty() {
                continue;
            }

            if input.eq_ignore_ascii_case("quit") || input.eq_ignore_ascii_case("exit") {
                println!("Goodbye!");
                break;
            }

            match self.query(input).await {
                Ok(answer) => {
                    println!("\n{}", answer);
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                }
            }
        }

        Ok(())
    }
}

// 重新导出需要的类型
use schema::Plan;

#[tokio::main]
async fn main() -> Result<()> {
    // 初始化日志
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .with_target(true)
        .with_thread_ids(true)
        .finish();

    tracing::subscriber::set_global_default(subscriber)
        .context("Failed to set tracing subscriber")?;

    info!("Starting RAG application...");

    // 加载配置
    let config = match AppConfig::from_env() {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to load config: {}", e);
            println!("错误：无法加载配置");
            println!("请确保设置了以下环境变量：");
            println!("  - OPENAI_API_KEY");
            println!("  - ENABLE_WEB_SEARCH (可选，true/false)");
            println!("  - TAVILY_API_KEY (可选，用于网络搜索)");
            return Err(e);
        }
    };

    info!("Configuration loaded successfully");

    // 创建应用
    let mut app = RagApp::new(config).await?;
    info!("RAG application initialized");

    // 如果有命令行参数，直接处理查询
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        let query = args[1..].join(" ");
        match app.query(&query).await {
            Ok(answer) => {
                println!("{}", answer);
            }
            Err(e) => {
                eprintln!("Error: {}", e);
            }
        }
        return Ok(());
    }

    // 否则运行交互式会话
    app.run_interactive().await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_from_env_partial() {
        // 即使环境变量不存在，也应该能创建配置（使用默认值）
        std::env::set_var("OPENAI_API_KEY", "test_key");
        let config = AppConfig::from_env().unwrap();
        assert_eq!(config.openai_api_key, "test_key");
        assert!(!config.enable_web_search);
    }
}
