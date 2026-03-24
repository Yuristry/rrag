# RAG 应用架构设计文档

## 概述

本项目实现了一个基于 **Plan-and-Execute** 模式的 RAG（检索增强生成）应用，使用 Rust 语言开发。该架构特别适合处理需要多步骤推理和多种信息源结合的复杂查询。

## 架构设计

### 核心组件

```
┌─────────────────────────────────────────────────────────┐
│                     RagApp                              │
│  ┌─────────────┐         ┌─────────────────────────┐   │
│  │  Planner    │ ──────► │      Executor           │   │
│  │  (规划器)   │  Plan   │  ┌─────┬─────┬─────┐   │   │
│  └─────────────┘         │  │Tool1│Tool2│Tool3│   │   │
│                          │  └─────┴─────┴─────┘   │   │
│                          └─────────────────────────┘   │
└─────────────────────────────────────────────────────────┘
         ▲                              │
         │                              ▼
┌─────────────────┐            ┌─────────────────┐
│  Vector Store   │            │  External APIs  │
│  (向量存储)     │            │  (外部 API)     │
└─────────────────┘            └─────────────────┘
```

### 模块职责

#### 1. Schema 层 (`schema/`)
- **职责**: 定义核心数据结构
- **关键类型**:
  - `Plan`: 执行计划
  - `Step`: 执行步骤
  - `StepType`: 步骤类型枚举
  - `StepStatus`: 步骤状态
  - `SearchResult`: 检索结果

#### 2. Agent 层 (`agent/`)
- **Planner (规划器)**:
  - 接收用户查询
  - 分析查询意图
  - 生成步骤序列
  - 处理依赖关系
  
- **Executor (执行器)**:
  - 按顺序执行步骤
  - 管理步骤状态
  - 处理错误和重试
  - 收集执行结果

#### 3. Tools 层 (`tools/`)
- **RagSearchTool**: 向量检索工具
- **WebSearchTool**: 网络搜索工具
- **Embedder**: 文本向量化

#### 4. RAG 层 (`rag/`)
- **DocumentLoader**: 文档加载和分块
- **VectorStore**: 向量存储（支持内存/Qdrant）

### 数据流

```
用户查询
   │
   ▼
┌─────────────────┐
│   Planner       │ 1. 规划阶段
│   create_plan() │
└─────────────────┘
   │
   ▼
Plan {
  steps: [
    Step1(vector_search),
    Step2(web_search),
    Step3(synthesis)
  ]
}
   │
   ▼
┌─────────────────┐
│   Executor      │ 2. 执行阶段
│   execute_plan()│
└─────────────────┘
   │
   ├─► Step1: 向量检索 ──► 获取文档片段
   ├─► Step2: 网络搜索 ──► 获取最新信息
   └─► Step3: 综合总结 ──► 生成最终答案
   │
   ▼
最终答案
```

## 设计模式

### 1. 策略模式 (Strategy Pattern)
- `VectorStore` 枚举支持多种后端实现（内存、Qdrant）
- `Embedder` 枚举支持多种嵌入模型（OpenAI、本地）

### 2. 命令模式 (Command Pattern)
- 每个 `Step` 封装一个可执行的操作
- `StepType` 定义操作类型
- `Executor` 作为调用者执行命令

### 3. 状态模式 (State Pattern)
- `StepStatus` 和 `PlanStatus` 管理执行状态
- 状态转换驱动工作流

### 4. 依赖注入 (Dependency Injection)
- 工具通过 `Arc<T>` 注入
- 配置通过结构体传递

## 关键特性实现

### 1. 动态规划
```rust
// planner.rs
pub async fn create_plan(&self, query: &str) -> Result<Plan> {
    // 基于规则决定步骤
    if query.contains("最新") {
        plan.add_step(web_search_step);
    }
    plan.add_step(vector_search_step);
    plan.add_step(synthesis_step);
    Ok(plan)
}
```

### 2. 依赖跟踪
```rust
// plan.rs
pub fn dependencies_met(&self, steps: &[Step]) -> bool {
    self.dependencies.iter().all(|dep_id| {
        steps.iter()
            .find(|s| s.id == *dep_id)
            .map(|s| s.status == StepStatus::Completed)
            .unwrap_or(false)
    })
}
```

### 3. 混合检索
```rust
// store.rs
pub async fn hybrid_search(
    &mut self,
    query_embedding: Vec<f32>,
    keyword_query: &str,
    top_k: usize,
) -> Result<Vec<SearchResult>> {
    let vector_results = self.search(&query_embedding, top_k).await?;
    let keyword_results = self.keyword_search(keyword_query, top_k);
    // 合并并去重
    Ok(merged_results)
}
```

### 4. 状态机管理
```rust
// executor.rs
while !plan.all_steps_completed() {
    if let Some(step_index) = plan.get_next_executable_step_index() {
        self.execute_step(plan, step_index).await?;
    } else {
        self.mark_skipped_steps(plan);
        break;
    }
}
```

## 扩展点

### 添加新的工具
1. 在 `tools/` 目录创建新文件
2. 实现工具的 `execute` 方法
3. 在 `mod.rs` 中导出
4. 在 `Executor` 中添加调用逻辑

### 添加新的向量存储后端
1. 实现 `VectorStore` 枚举的新变体
2. 实现 `add_chunks` 和 `search` 方法
3. 更新配置结构

### 自定义规划策略
1. 继承或重写 `Planner::create_plan`
2. 实现自己的规划逻辑（可使用 LLM）

## 性能考虑

1. **异步 IO**: 所有 IO 操作都是异步的
2. **并行执行**: 无依赖的步骤可以并行执行
3. **连接池**: HTTP 客户端复用连接
4. **内存管理**: 使用 `Arc` 共享大数据

## 安全考虑

1. **API Key 管理**: 通过环境变量，不硬编码
2. **输入验证**: 所有外部输入都经过验证
3. **错误处理**: 使用 `anyhow::Result` 统一错误处理
4. **资源清理**: RAII 确保资源正确释放

## 未来改进方向

1. **LLM 集成**: 使用 LLM 进行智能规划
2. **持久化存储**: 集成 Qdrant/Chroma
3. **缓存机制**: 缓存常见查询结果
4. **监控指标**: 添加 Prometheus 指标
5. **批处理**: 支持批量文档处理
6. **多模态**: 支持图片和 PDF 处理

## 结论

该架构通过 Plan-and-Execute 模式实现了灵活的 RAG 系统，具有良好的可扩展性和维护性。核心设计原则是模块化和关注点分离，使得各个组件可以独立演进。
