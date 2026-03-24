use crate::schema::{Plan, Step, StepType, PlanStatus};
use anyhow::Result;
use tracing::info;

/// 规划器配置
#[derive(Debug, Clone)]
pub struct PlannerConfig {
    /// 最大步骤数
    pub max_steps: usize,
    /// 是否允许并行步骤
    pub allow_parallel: bool,
}

impl Default for PlannerConfig {
    fn default() -> Self {
        Self {
            max_steps: 10,
            allow_parallel: true,
        }
    }
}

/// 规划器（简化的基于规则的规划器）
pub struct Planner {
    config: PlannerConfig,
}

impl Planner {
    /// 创建新的规划器
    pub fn new(config: PlannerConfig) -> Self {
        Self { config }
    }

    /// 为查询生成执行计划（使用规则而非 LLM）
    pub async fn create_plan(&self, query: &str) -> Result<Plan> {
        info!("Creating plan for query: {}", query);

        let mut plan = Plan::new(query.to_string());
        plan.status = PlanStatus::Executing;

        // 简单规则：根据查询关键词决定步骤
        let query_lower = query.to_lowercase();

        // 步骤 1: 向量检索
        let vector_search = Step::new(
            format!("检索关于 '{}' 的文档", query),
            StepType::VectorSearch {
                query: query.to_string(),
                top_k: 5,
            },
        );
        plan.add_step(vector_search);

        // 如果查询包含"最新"、"新闻"等词，添加网络搜索
        if query_lower.contains("最新") || query_lower.contains("新闻") || query_lower.contains("2024") {
            let web_search = Step::new(
                format!("搜索关于 '{}' 的最新信息", query),
                StepType::ApiCall {
                    endpoint: "web_search".to_string(),
                    params: query.to_string(),
                },
            ).with_dependencies(vec![plan.steps[0].id.clone()]);
            plan.add_step(web_search);
        }

        // 最后一步：综合总结
        let synthesis = Step::new(
            "综合所有信息给出答案".to_string(),
            StepType::Synthesis,
        ).with_dependencies(
            plan.steps.iter().map(|s| s.id.clone()).collect()
        );
        plan.add_step(synthesis);

        info!("Plan created with {} steps", plan.steps.len());
        Ok(plan)
    }

    /// 重新规划（基于执行结果）
    pub async fn replan(&self, original_query: &str, current_plan: &Plan) -> Result<Plan> {
        info!("Replanning based on execution results");

        // 获取已完成的步骤结果
        let completed_results: Vec<_> = current_plan.get_completed_results();
        
        if completed_results.is_empty() {
            // 如果没有完成任何步骤，返回原计划
            return Ok(current_plan.clone());
        }

        // 简单实现：添加一个额外的推理步骤
        let mut new_plan = current_plan.clone();
        
        let reasoning_step = Step::new(
            format!("深入分析：{}", original_query),
            StepType::Reasoning {
                prompt: format!("基于已有信息，详细分析：{}", original_query),
            },
        ).with_dependencies(
            completed_results.iter().map(|s| s.id.clone()).collect()
        );
        
        new_plan.add_step(reasoning_step);
        new_plan.status = PlanStatus::Executing;
        
        Ok(new_plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_simple_plan() {
        let planner = Planner::new(PlannerConfig::default());
        let plan = planner.create_plan("Rust 是什么？").await.unwrap();
        
        assert_eq!(plan.original_query, "Rust 是什么？");
        assert!(plan.steps.len() >= 2); // 至少检索和总结两步
        
        // 第一步应该是向量检索
        match &plan.steps[0].step_type {
            StepType::VectorSearch { query, .. } => {
                assert!(query.contains("Rust"));
            }
            _ => panic!("First step should be vector search"),
        }
        
        // 最后一步应该是总结
        match &plan.steps[plan.steps.len() - 1].step_type {
            StepType::Synthesis => {}
            _ => panic!("Last step should be synthesis"),
        }
    }

    #[tokio::test]
    async fn test_create_plan_with_web_search() {
        let planner = Planner::new(PlannerConfig::default());
        let plan = planner.create_plan("最新的 Rust 新闻").await.unwrap();
        
        // 应该包含网络搜索步骤
        let has_web_search = plan.steps.iter().any(|s| {
            matches!(s.step_type, StepType::ApiCall { endpoint, .. } if endpoint == "web_search")
        });
        assert!(has_web_search);
    }
}
