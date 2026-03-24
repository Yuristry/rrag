use crate::schema::{Plan, Step, StepStatus, StepType};
use crate::tools::{RagSearchTool, WebSearchTool, RagSearchParams, WebSearchParams};
use anyhow::Result;
use std::sync::Arc;
use tracing::{info, warn, error};

/// 执行器配置
#[derive(Debug, Clone)]
pub struct ExecutorConfig {
    /// 单步骤超时时间（秒）
    pub step_timeout_secs: u64,
    /// 最大重试次数
    pub max_retries: usize,
    /// 是否启用详细日志
    pub verbose: bool,
}

impl Default for ExecutorConfig {
    fn default() -> Self {
        Self {
            step_timeout_secs: 60,
            max_retries: 3,
            verbose: true,
        }
    }
}

/// 执行器
pub struct Executor {
    rag_tool: Option<Arc<RagSearchTool>>,
    web_tool: Option<Arc<WebSearchTool>>,
    config: ExecutorConfig,
}

impl Executor {
    /// 创建新的执行器
    pub fn new(
        rag_tool: Option<Arc<RagSearchTool>>,
        web_tool: Option<Arc<WebSearchTool>>,
        config: ExecutorConfig,
    ) -> Self {
        Self {
            rag_tool,
            web_tool,
            config,
        }
    }

    /// 执行整个计划
    pub async fn execute_plan(&self, plan: &mut Plan) -> Result<()> {
        info!("Starting execution of plan: {}", plan.id);
        plan.status = crate::schema::PlanStatus::Executing;

        let mut iteration = 0;
        let max_iterations = plan.steps.len() * 2; // 防止无限循环

        while !plan.all_steps_completed() && iteration < max_iterations {
            iteration += 1;

            // 获取下一个可执行的步骤
            if let Some(step_index) = plan.get_next_executable_step_index() {
                plan.current_step_index = Some(step_index);
                
                // 执行步骤
                if let Err(e) = self.execute_step(plan, step_index).await {
                    error!("Step execution failed: {}", e);
                    
                    // 标记为失败
                    plan.steps[step_index].mark_failed(e.to_string());
                }
            } else {
                // 没有可执行的步骤，但并非所有步骤都完成
                warn!("No executable steps found, but plan is not complete");
                
                // 检查是否有步骤因依赖失败而需要跳过
                self.mark_skipped_steps(plan);
                
                if plan.all_steps_completed() {
                    break;
                }
                
                // 如果仍有未完成步骤，可能需要重新规划
                plan.status = crate::schema::PlanStatus::Replanning;
                return Ok(());
            }
        }

        // 检查执行结果
        if plan.has_failed_steps() {
            plan.status = crate::schema::PlanStatus::Failed;
        } else {
            plan.status = crate::schema::PlanStatus::Completed;
            
            // 生成最终答案
            self.generate_final_answer(plan)?;
        }

        Ok(())
    }

    /// 执行单个步骤
    async fn execute_step(&self, plan: &mut Plan, step_index: usize) -> Result<()> {
        // 先克隆需要的数据，避免借用冲突
        let (step_id, step_description, step_type) = {
            let step = &plan.steps[step_index];
            (
                step.id.clone(),
                step.description.clone(),
                step.step_type.clone(),
            )
        };
        
        info!("Executing step {}: {}", step_id, step_description);
        plan.steps[step_index].mark_running();

        // 获取依赖步骤的结果
        let dependency_results = {
            let step = &plan.steps[step_index];
            step.get_dependency_results(&plan.steps)
        };

        // 根据步骤类型执行
        let result = match &step_type {
            StepType::VectorSearch { query, top_k } => {
                self.execute_vector_search(query, *top_k).await?
            }
            StepType::KeywordSearch { query, top_k } => {
                self.execute_keyword_search(query, *top_k).await?
            }
            StepType::ApiCall { endpoint, params } => {
                self.execute_api_call(endpoint, params).await?
            }
            StepType::Extract { .. } => {
                self.execute_extract(None, &dependency_results).await?
            }
            StepType::Rerank { .. } => {
                self.execute_rerank(&[], &dependency_results).await?
            }
            StepType::Reasoning { prompt } => {
                self.execute_reasoning(prompt, &dependency_results).await?
            }
            StepType::Synthesis => {
                self.execute_synthesis(&plan.original_query, &dependency_results).await?
            }
        };

        plan.steps[step_index].mark_completed(result);
        info!("Step completed successfully");

        Ok(())
    }

    /// 执行向量检索
    async fn execute_vector_search(&self, query: &str, top_k: usize) -> Result<String> {
        if let Some(ref tool) = self.rag_tool {
            let params = RagSearchParams {
                query: query.to_string(),
                top_k,
                use_hybrid: false,
            };
            let results = tool.search(params).await?;
            Ok(RagSearchTool::format_results(&results))
        } else {
            warn!("RAG tool not configured, returning empty result");
            Ok("No RAG tool available".to_string())
        }
    }

    /// 执行关键词搜索
    async fn execute_keyword_search(&self, query: &str, top_k: usize) -> Result<String> {
        if let Some(ref tool) = self.rag_tool {
            let params = RagSearchParams {
                query: query.to_string(),
                top_k,
                use_hybrid: true,
            };
            let results = tool.search(params).await?;
            Ok(RagSearchTool::format_results(&results))
        } else {
            warn!("RAG tool not configured, returning empty result");
            Ok("No RAG tool available".to_string())
        }
    }

    /// 执行 API 调用
    async fn execute_api_call(&self, endpoint: &str, params: &str) -> Result<String> {
        match endpoint {
            "web_search" => {
                if let Some(ref tool) = self.web_tool {
                    let search_params = WebSearchParams {
                        query: params.to_string(),
                        num_results: 5,
                    };
                    let results = tool.search(search_params).await?;
                    Ok(WebSearchTool::format_results(&results))
                } else {
                    warn!("Web search tool not configured");
                    Ok("No web search tool available".to_string())
                }
            }
            _ => {
                warn!("Unknown endpoint: {}", endpoint);
                Ok(format!("Unknown API endpoint: {}", endpoint))
            }
        }
    }

    /// 执行文本提取
    async fn execute_extract(
        &self,
        _source_step_id: Option<&String>,
        dependency_results: &[String],
    ) -> Result<String> {
        // 简单实现：返回所有依赖结果
        if !dependency_results.is_empty() {
            Ok(dependency_results.join("\n\n"))
        } else {
            Ok("No source text to extract from".to_string())
        }
    }

    /// 执行重排序
    async fn execute_rerank(
        &self,
        _source_step_ids: &[String],
        dependency_results: &[String],
    ) -> Result<String> {
        // TODO: 集成 Cohere Rerank 或其他重排序服务
        // 这里简单合并所有结果
        Ok(dependency_results.join("\n\n---\n\n"))
    }

    /// 执行逻辑推理
    async fn execute_reasoning(&self, prompt: &str, dependency_results: &[String]) -> Result<String> {
        // TODO: 调用 LLM 进行推理
        // 这里简单返回上下文
        Ok(format!(
            "基于以下信息进行推理：\n{}\n\n问题：{}",
            dependency_results.join("\n\n"),
            prompt
        ))
    }

    /// 执行综合总结
    async fn execute_synthesis(
        &self,
        original_query: &str,
        dependency_results: &[String],
    ) -> Result<String> {
        if dependency_results.is_empty() {
            return Ok("未找到相关信息来回答这个问题。".to_string());
        }

        let context = dependency_results
            .iter()
            .enumerate()
            .map(|(i, r)| format!("[信息 {}]:\n{}", i + 1, r))
            .collect::<Vec<_>>()
            .join("\n\n");

        // TODO: 调用 LLM 生成综合答案
        // 这里简单返回格式化的结果
        Ok(format!(
            r#"# 关于 "{}" 的回答

根据检索到的信息：

{}

---
*以上是基于现有知识库生成的答案。*"#,
            original_query, context
        ))
    }

    /// 生成最终答案
    fn generate_final_answer(&self, plan: &mut Plan) -> Result<()> {
        // 查找 synthesis 步骤的结果
        let synthesis_result = plan
            .steps
            .iter()
            .find(|s| matches!(s.step_type, StepType::Synthesis))
            .and_then(|s| s.result.clone());

        if let Some(answer) = synthesis_result {
            plan.final_answer = Some(answer);
        } else {
            // 如果没有 synthesis 步骤，尝试从最后一步获取答案
            if let Some(last_completed) = plan.get_completed_results().last() {
                plan.final_answer = last_completed.result.clone();
            }
        }

        Ok(())
    }

    /// 标记因依赖失败而需要跳过的步骤
    fn mark_skipped_steps(&self, plan: &mut Plan) {
        for i in 0..plan.steps.len() {
            if plan.steps[i].status == StepStatus::Pending {
                // 检查是否有依赖失败
                let has_failed_dependency = plan.steps[i]
                    .dependencies
                    .iter()
                    .any(|dep_id| {
                        plan.steps
                            .iter()
                            .find(|s| s.id == *dep_id)
                            .map(|s| s.status == StepStatus::Failed)
                            .unwrap_or(false)
                    });

                if has_failed_dependency {
                    plan.steps[i].status = StepStatus::Skipped;
                    plan.steps[i].error = Some("Dependency failed".to_string());
                }
            }
        }
    }
}

/// 执行结果
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    pub success: bool,
    pub plan_id: String,
    pub final_answer: Option<String>,
    pub steps_summary: Vec<StepSummary>,
}

#[derive(Debug, Clone)]
pub struct StepSummary {
    pub id: String,
    pub description: String,
    pub status: StepStatus,
    pub error: Option<String>,
}

impl From<&Step> for StepSummary {
    fn from(step: &Step) -> Self {
        Self {
            id: step.id.clone(),
            description: step.description.clone(),
            status: step.status.clone(),
            error: step.error.clone(),
        }
    }
}

impl From<&Plan> for ExecutionResult {
    fn from(plan: &Plan) -> Self {
        Self {
            success: plan.status == crate::schema::PlanStatus::Completed,
            plan_id: plan.id.clone(),
            final_answer: plan.final_answer.clone(),
            steps_summary: plan.steps.iter().map(StepSummary::from).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_executor_creation() {
        let executor = Executor::new(None, None, ExecutorConfig::default());
        assert_eq!(executor.config.max_retries, 3);
    }

    #[tokio::test]
    async fn test_mark_skipped_steps() {
        let mut plan = Plan::new("test query".to_string());
        
        // 添加一个失败的步骤
        let mut step1 = Step::new("step 1".to_string(), StepType::Synthesis);
        step1.mark_failed("error".to_string());
        plan.add_step(step1);
        
        // 添加一个依赖它的待执行步骤
        let mut step2 = Step::new("step 2".to_string(), StepType::Synthesis);
        step2.dependencies = vec![plan.steps[0].id.clone()];
        plan.add_step(step2);
        
        let executor = Executor::new(
            None,
            None,
            ExecutorConfig::default(),
        );
        
        executor.mark_skipped_steps(&mut plan);
        
        assert_eq!(plan.steps[1].status, StepStatus::Skipped);
    }
}
