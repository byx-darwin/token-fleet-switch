# Specs

All specs for AI to generate code.

## Index

| # | File | Description |
|---|------|-------------|
| 0001 | [product-requirements](0001-product-requirements.md) | Product requirements and feature scope |
| 0002 | [architecture](0002-architecture.md) | System architecture, crate layout, data flow |
| 0003 | [pseudocode](0003-pseudocode.md) | Interface design, algorithms, API contracts |
| 0004 | [proxy-mode-design](0004-proxy-mode-design.md) | Proxy vs Direct mode, sidecar lifecycle, settings management |
| 0005 | [integration-with-agent-proxy](0005-integration-with-agent-proxy.md) | Integration plan with agent-proxy-rust, 7-step implementation |
| 0006 | [database-split-strategy](0006-database-split-strategy.md) | Three-way DB split, schema comparison, Admin API access |
| 0007 | [auth-and-permission](0007-auth-and-permission.md) | 3-tier auth, role mapping, key lifecycle, admin/proxy separation |
| 0008 | [cross-platform-keychain](0008-cross-platform-keychain.md) | Windows DPAPI, Linux libsecret/encrypted-file, fallback strategy |
| 0009 | [session-storage-design](0009-session-storage-design.md) | SQLite + 会话压缩 + 恢复/删除 + 项目筛选 + V3 摘要 + AiClient |
| 0010 | [settings-page](0010-settings-page.md) | 全局设置页 (AI配置 / 扫描 / 显示), 导航结构, AiClient 设计 |
| 0011 | [migration-to-rust-gui-template](0011-migration-to-rust-gui-template.md) | 迁移至 rust-gui-template 脚手架：crate 合并、前端升级、构建系统、CI/CD 整合 |
| 0012 | [codex-model-alias-design](0012-codex-model-alias-design.md) | Codex 模型别名设计 |
| 0013 | [provider-channel-model-management](0013-provider-channel-model-management.md) | 供应商/渠道/模型管理全栈设计，shadcn/ui + TanStack Query 全页面迁移 |
