use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 步骤状态枚举
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum StepStatus {
    /// 待执行
    Pending,
    /// 执行中
    Running,
    /// 已完成
    Completed,
    /// 执行失败
    Failed,
    /// 已跳过（依赖的步骤失败）
    Skipped,
}

/// 单个执行步骤
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    /// 步骤唯一标识
    pub id: String,
    /// 步骤描述
    pub description: String,
    /// 步骤类型：检索、工具调用、推理等
    pub step_type: StepType,
    /// 当前状态
    pub status: StepStatus,
    /// 依赖的步骤 ID 列表
    pub dependencies: Vec<String>,
    /// 执行结果
    pub result: Option<String>,
    /// 错误信息
    pub error: Option<String>,
}

/// 步骤类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StepType {
    /// 向量检索
    VectorSearch { query: String, top_k: usize },
    /// 关键词检索 (BM25)
    KeywordSearch { query: String, top_k: usize },
    /// 外部 API 调用
    ApiCall { endpoint: String, params: String },
    /// 文本提取/摘要
    Extract { source_step_id: Option<String> },
    /// 重排序
    Rerank { source_step_ids: Vec<String> },
    /// 逻辑推理
    Reasoning { prompt: String },
    /// 最终总结
    Synthesis,
}

impl Step {
    /// 创建新步骤
    pub fn new(description: String, step_type: StepType) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            description,
            step_type,
            status: StepStatus::Pending,
            dependencies: Vec::new(),
            result: None,
            error: None,
        }
    }

    /// 设置依赖
    pub fn with_dependencies(mut self, deps: Vec<String>) -> Self {
        self.dependencies = deps;
        self
    }

    /// 标记为执行中
    pub fn mark_running(&mut self) {
        self.status = StepStatus::Running;
    }

    /// 标记为完成
    pub fn mark_completed(&mut self, result: String) {
        self.status = StepStatus::Completed;
        self.result = Some(result);
    }

    /// 标记为失败
    pub fn mark_failed(&mut self, error: String) {
        self.status = StepStatus::Failed;
        self.error = Some(error);
    }

    /// 检查依赖是否都已完成
    pub fn dependencies_met(&self, steps: &[Step]) -> bool {
        self.dependencies.iter().all(|dep_id| {
            steps
                .iter()
                .find(|s| s.id == *dep_id)
                .map(|s| s.status == StepStatus::Completed)
                .unwrap_or(false)
        })
    }

    /// 获取依赖步骤的结果
    pub fn get_dependency_results(&self, steps: &[Step]) -> Vec<String> {
        self.dependencies
            .iter()
            .filter_map(|dep_id| {
                steps
                    .iter()
                    .find(|s| s.id == *dep_id)
                    .and_then(|s| s.result.clone())
            })
            .collect()
    }
}

/// 执行计划
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    /// 计划唯一标识
    pub id: String,
    /// 原始用户查询
    pub original_query: String,
    /// 所有步骤
    pub steps: Vec<Step>,
    /// 当前执行到的步骤索引
    pub current_step_index: Option<usize>,
    /// 计划整体状态
    pub status: PlanStatus,
    /// 最终答案
    pub final_answer: Option<String>,
}

/// 计划状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PlanStatus {
    /// 规划中
    Planning,
    /// 执行中
    Executing,
    /// 需要重新规划
    Replanning,
    /// 已完成
    Completed,
    /// 执行失败
    Failed,
}

impl Plan {
    /// 创建新计划
    pub fn new(original_query: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            original_query,
            steps: Vec::new(),
            current_step_index: None,
            status: PlanStatus::Planning,
            final_answer: None,
        }
    }

    /// 添加步骤
    pub fn add_step(&mut self, step: Step) {
        self.steps.push(step);
    }

    /// 获取下一个可执行的步骤索引
    pub fn get_next_executable_step_index(&self) -> Option<usize> {
        for (i, step) in self.steps.iter().enumerate() {
            if step.status == StepStatus::Pending && step.dependencies_met(&self.steps) {
                return Some(i);
            }
        }
        None
    }

    /// 检查所有步骤是否完成
    pub fn all_steps_completed(&self) -> bool {
        self.steps
            .iter()
            .all(|s| s.status == StepStatus::Completed || s.status == StepStatus::Skipped)
    }

    /// 检查是否有步骤失败
    pub fn has_failed_steps(&self) -> bool {
        self.steps.iter().any(|s| s.status == StepStatus::Failed)
    }

    /// 获取所有已完成步骤的结果
    pub fn get_completed_results(&self) -> Vec<&Step> {
        self.steps
            .iter()
            .filter(|s| s.status == StepStatus::Completed)
            .collect()
    }
}

/// 检索结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    /// 内容片段
    pub content: String,
    /// 来源文档
    pub source: String,
    /// 相似度得分
    pub score: f32,
    /// 元数据
    pub metadata: std::collections::HashMap<String, String>,
}
