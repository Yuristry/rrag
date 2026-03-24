# RAG 应用 - 基于 Rust 的 Plan-and-Execute 模式

一个使用 Rust 构建的检索增强生成 (RAG) 应用，采用 Plan-and-Execute 模式处理复杂查询。

## 特性

### 核心功能
- **Plan-and-Execute 模式**: 将复杂查询分解为可执行的步骤序列
- **动态规划**: Planner 根据查询自动生成执行计划
- **混合检索**: 支持向量相似度搜索 + 关键词全文本搜索
- **多工具集成**: RAG 检索、网络搜索 (Tavily/Serper)、文本提取等
- **状态机管理**: 完整的步骤状态跟踪和错误处理
- **依赖跟踪**: 步骤间依赖关系自动管理

### 技术栈
- **Tokio**: 异步运行时
- **Reqwest**: HTTP 客户端
- **Serde**: 序列化支持
- **Tracing**: 日志和追踪
- **Qdrant** (可选): 向量数据库（当前支持内存存储）

## 项目结构

```
src/
├── main.rs          # 程序入口和 RagApp 主结构
├── agent/           # Agent 核心逻辑
│   ├── mod.rs
│   ├── planner.rs   # 规划器 - 生成执行计划
│   └── executor.rs  # 执行器 - 执行计划步骤
├── tools/           # 工具集
│   ├── mod.rs
│   ├── rag_search.rs # RAG 检索工具
│   └── web_search.rs # 网络搜索工具
├── rag/             # RAG 核心组件
│   ├── mod.rs
│   ├── loader.rs    # 文档加载与分块
│   └── store.rs     # 向量存储管理
└── schema/          # 数据模型
    ├── mod.rs
    └── plan.rs      # Plan/Step 定义
```

## 快速开始

### 1. 环境准备

```bash
# 复制环境变量配置
cp .env.example .env

# 编辑 .env 文件，填入你的 OpenAI API key
```

### 2. 编译运行

```bash
# 编译
cargo build --release

# 运行交互式会话
cargo run

# 或直接查询
cargo run -- "Rust 的异步编程模型是什么？"
```

## 使用示例

### 命令行查询

```bash
# 设置环境变量
export OPENAI_API_KEY="your-api-key-here"

# 运行查询
cargo run -- "如何实现 Rust 中的并发？"
```

### 交互式会话

```bash
cargo run
```

然后输入你的问题，例如：
```
> Rust 的异步编程模型是什么？
```

### Plan-and-Execute 工作流程

1. **规划阶段**: Planner 接收用户查询，生成包含多个步骤的执行计划
   - 分析查询关键词
   - 决定是否需要向量检索、网络搜索等
   
2. **执行阶段**: Executor 按依赖顺序执行每个步骤
   - `vector_search`: 从向量数据库检索
   - `keyword_search`: 关键词搜索
   - `api_call`: 调用外部 API（如网络搜索）
   - `extract`: 信息提取
   - `rerank`: 结果重排序
   - `reasoning`: 逻辑推理
   - `synthesis`: 综合总结

3. **输出答案**: 综合所有步骤的结果生成最终答案

## 配置说明

| 环境变量 | 说明 | 默认值 |
|---------|------|--------|
| `OPENAI_API_KEY` | OpenAI API 密钥 (必需) | - |
| `ENABLE_WEB_SEARCH` | 启用网络搜索 | false |
| `TAVILY_API_KEY` | Tavily API 密钥 | - |

## 数据结构

### Plan (执行计划)
```rust
pub struct Plan {
    pub id: String,                    // 计划唯一标识
    pub original_query: String,        // 原始用户查询
    pub steps: Vec<Step>,              // 所有步骤
    pub current_step_index: Option<usize>,
    pub status: PlanStatus,            // 计划状态
    pub final_answer: Option<String>,  // 最终答案
}
```

### Step (执行步骤)
```rust
pub struct Step {
    pub id: String,
    pub description: String,
    pub step_type: StepType,  // 步骤类型
    pub status: StepStatus,   // 执行状态
    pub dependencies: Vec<String>,  // 依赖的步骤 ID
    pub result: Option<String>,     // 执行结果
    pub error: Option<String>,      // 错误信息
}
```

### StepType (步骤类型)
- `VectorSearch`: 向量相似度检索
- `KeywordSearch`: 关键词全文本搜索
- `ApiCall`: 外部 API 调用
- `Extract`: 文本提取
- `Rerank`: 结果重排序
- `Reasoning`: 逻辑推理
- `Synthesis`: 综合总结

## 扩展开发

### 添加自定义工具

在 `tools/` 目录下创建新文件：

```rust
// tools/my_tool.rs
use anyhow::Result;

pub struct MyTool {
    // 工具配置
}

impl MyTool {
    pub fn new() -> Self {
        Self {}
    }

    pub async fn execute(&self, params: MyParams) -> Result<String> {
        // 实现工具逻辑
        Ok("result".to_string())
    }
}
```

然后在 `tools/mod.rs` 中导出。

### 自定义规划策略

修改 `agent/planner.rs` 中的 `create_plan` 方法，添加你自己的规划逻辑。

## 测试

```bash
# 运行所有测试
cargo test

# 运行特定测试
cargo test -- test_create_simple_plan
```

## 当前限制

1. **向量存储**: 当前默认使用内存存储，重启后数据丢失。可以扩展支持 Qdrant、Chroma 等持久化向量数据库。

2. **Embedding**: 仅支持 OpenAI Embedding API。可以添加本地 embedding 模型支持（如 BERT、Sentence Transformers）。

3. **规划器**: 当前使用基于规则的简单规划器。可以集成 LLM 实现更智能的任务分解。

4. **LLM 集成**: 推理和总结步骤目前是简单的文本格式化。可以集成 OpenAI GPT、Anthropic Claude 等 LLM。

## 许可证

MIT License
