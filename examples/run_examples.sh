#!/bin/bash
# RAG 应用使用示例

echo "=== RAG 应用示例 ==="
echo ""

# 检查 OPENAI_API_KEY 是否设置
if [ -z "$OPENAI_API_KEY" ]; then
    echo "错误：请先设置 OPENAI_API_KEY 环境变量"
    echo "使用方法："
    echo "  export OPENAI_API_KEY='your-api-key-here'"
    echo "  $0"
    exit 1
fi

echo "OpenAI API Key 已配置"
echo ""

# 构建项目
echo "正在构建项目..."
cargo build --release 2>&1 | tail -5
echo ""

# 示例 1: 简单查询
echo "=== 示例 1: 简单查询 ==="
cargo run --release -- "什么是 Rust 编程语言？"
echo ""

# 示例 2: 需要最新信息的查询
echo "=== 示例 2: 需要最新信息的查询 ==="
cargo run --release -- "最新的 Rust 版本有什么特性？"
echo ""

# 示例 3: 技术性查询
echo "=== 示例 3: 技术性查询 ==="
cargo run --release -- "Rust 中的异步编程模型是什么？"
echo ""

echo "=== 所有示例完成 ==="
