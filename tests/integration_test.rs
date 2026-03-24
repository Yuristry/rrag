use rrag::{RagApp, AppConfig};

#[tokio::test]
#[ignore] // 需要 API keys 和 Qdrant 服务
async fn test_full_workflow() {
    // 设置环境变量（实际使用时从 .env 文件加载）
    std::env::set_var("OPENAI_API_KEY", "test_key");
    std::env::set_var("QDRANT_HOST", "localhost");
    
    let config = AppConfig::from_env().unwrap();
    let app = RagApp::new(config).await.unwrap();
    
    // 测试查询
    let result = app.query("Rust 的异步编程模型是什么？").await;
    assert!(result.is_ok());
}
