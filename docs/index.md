# Documentation Index

This directory contains reusable project documentation for the template repository.

## Agent workflow

- [CodeGraph Usage](./codegraph-usage.md) — 通用代码图谱/关系分析教程，用于快速理解仓库结构、调用链和影响面。

## Architecture design

- [Git Dependency Integration](./design/git-dependency-integration.md) — 通过 Cargo git dependency 将 agent-proxy-rust axum server 内嵌入桌面应用，废弃独立 sidecar 进程。

## Development workflow

- [Pre-commit Usage](./pre-commit-usage.md) — how to install and run repository pre-commit hooks.

## Development workflow

- [Pre-commit Usage](./pre-commit-usage.md) — how to install and run repository pre-commit hooks.
- [高风险任务处理规范](./high-risk-task-guideline.md) — 高风险改动的协作、测试与审查要求。
- [提示词模板库](./prompt-template-library.md) — 常用任务提示词模板，可直接复制使用。
- [文档搜索索引](./search.md) — GitHub 可渲染的轻量检索入口。

## 推荐阅读顺序

1. 先看 [提示词模板库](./prompt-template-library.md)，拿到可直接复制的任务模板。
2. 涉及重构、安全、兼容性等高风险改动时，补充阅读 [高风险任务处理规范](./high-risk-task-guideline.md)。
3. 需要快速定位主题时，使用 [文档搜索索引](./search.md)。

Owner: baoyx · 版本：v1.0 · 生效日期：2026-05-21 · 最后更新：2026-05-21
4. 发布流程参考 [发布指南](./release-guide.md)。
