# 0001 - 产品需求规格

## 产品定位

面向开发者的 AI 编码代理运维控制台（桌面 GUI），核心聚焦五个维度：

- **链路稳定性** — 多渠道无感故障转移，429/5xx 自动切换
- **成本管控** — 项目/人员/Agent 多维消费分析 + 压缩节省量化
- **Agent 配置** — 一键安装 tokenless hooks + 模型配置
- **会话管理** — 浏览/搜索/恢复历史对话
- **创收插件** (Phase 3) — IP 代理 + PCDN 带宽共享，用闲置资源抵消 Agent 成本

## 底层依赖

| 项目 | 复用内容 |
|------|---------|
| agent-proxy-rust | model-router (渠道选择)、cost (成本追踪)、bridge (协议转换)、compress (压缩) |
| tokenless | agent hooks 安装 (10+ Agent)、schema/response 压缩、rtk 命令重写、环境就绪检测 |

## 功能需求

### 1. 链路稳定性

#### 1.1 厂商管理
- 厂商是模型的组织维度，用于 UI 筛选和分组（如按 Anthropic/OpenAI/Google 筛选模型）
- 厂商预设库：内置常见厂商列表
- 用途：模型列表按厂商过滤、渠道按厂商分组展示

#### 1.2 模型管理
- 每个模型归属一个厂商
- 客户端统一名称 + 跨渠道上游名称映射 + 参考定价
  ```
  厂商: Anthropic
    claude-sonnet → 直连: claude-sonnet-4-7
                  → AWS Bedrock: anthropic.claude-sonnet-4-7
                  → OpenRouter: anthropic/claude-sonnet-4-7
    claude-opus   → 直连: claude-opus-4-7
                  → ...
  ```
- 模型预设库：常见模型及映射关系，一键导入
- UI 支持按厂商筛选模型

#### 1.3 渠道管理
- 渠道 = 模型 + API Key + Base URL + 协议类型 + 计费类型 + 优先级
- 协议类型：Anthropic Messages / OpenAI Chat / OpenAI Responses
- API Key 安全存储（系统密钥链 / 加密本地存储）
- 计费类型：FlatFee(订阅/Coding Plan) / Metered(按量付费)
- FlatFee 渠道：设置月配额上限、配额耗尽策略（FallbackToMetered / Block）
- 渠道优先级排序（拖拽调整渠道链顺序）
- 渠道启用/禁用开关
- 渠道连通性测试

#### 1.4 渠道健康监控
- 实时健康状态面板：绿色(正常) / 黄色(冷却中) / 红色(不可用)
- 每个渠道显示：当前状态、最近失败原因(429/5xx/超时)、冷却倒计时
- **系统托盘**：图标颜色反映全局健康，右键菜单快速查看各渠道状态

#### 1.5 无感故障转移
- FlatFee(订阅) 优先 → Metered(按量) 兜底策略链
- 3 次连续失败 → 自动隔离渠道，60s 冷却
- 5xx 立即隔离，429 累计计数
- 配额耗尽时按策略处理：FallbackToMetered / Block
- **模型名保持不变** — 切换渠道对 Agent 透明
- 渠道恢复后自动切回

#### 1.6 系统托盘快速操作
- 托盘图标：全局健康状态指示（绿/黄/红）
- 右键菜单：当前活跃渠道、快速切换、代理开关
- 桌面通知：渠道异常切换、配额预警

#### 1.7 切换日志
- 实时切换事件流：时间、原因、从哪切到哪
- 事件保留周期可配置
- 切换事件与成本记录关联

### 2. 成本管控

#### 2.1 实时消费
- 当前会话/当前项目的实时费用流
- 本次消费、今日累计、本月累计

#### 2.2 项目报表
- 按项目维度：总费用、趋势图、模型分布
- 按渠道维度：订阅 vs 按量付费占比
- 时间范围筛选：日/周/月/自定义

#### 2.3 压缩节省
- tokenless schema 压缩节省量
- tokenless response 压缩节省量
- rtk 命令重写节省量
- 总节省金额/代币数、节省比例

#### 2.4 人员消费分析
- 按团队成员（开发者）维度统计消费
- 每人：总费用、使用模型偏好、活跃时段

#### 2.5 Agent 消费分析
- 按 Agent 类型（Claude Code / Codex / Gemini CLI / Cursor 等）统计消费
- 每个 Agent：请求次数、代币消耗、费用

### 3. Agent 一键配置

#### 3.0 CLI 依赖自动安装
- 首次启动时自动下载/解压 tokenless 和 rtk 二进制
- 通过 Tauri sidecar 机制内嵌，或从 GitHub Release 自动拉取最新版本
- 支持 macOS (arm64/x64)、Windows (x64)、Linux (x64/arm64)
- 版本检查与自动更新
- 将二进制安装到系统 PATH 或 App 私有目录

#### 3.1 Agent Hook 安装
- 选择 Agent 类型 → 自动执行：
  - 安装 tokenless PreToolUse/PostToolUse hooks
  - 配置 rtk 命令重写规则
  - 运行环境就绪检测（二进制、配置、权限、网络）
- 支持的 Agent：Claude Code、Cursor、Windsurf、Cline、Kilo Code、Antigravity、Augment、Gemini CLI、Copilot、OpenCode、Hermes、Pi

#### 3.2 模型与渠道配置
- 为每个 Agent 配置可用模型列表
- 模型-渠道映射关系的可视化编辑
- 跨 Agent 统一渠道配置（一次配渠道，所有 Agent 通用）
- 从 cc-switch 预设一键导入供应商

#### 3.3 Deep Link 导入
- 支持 `tfswitch://channel?name=xxx` URL 协议
- 一键导入渠道配置、模型映射
- 团队配置分发场景

#### 3.4 MCP/Skills/Prompts (Phase 2)
- MCP 服务器管理
- Skills 模板安装
- Prompt 模板管理

### 4. 会话管理

#### 4.1 会话浏览与搜索
- 扫描本地 Agent 会话文件（Claude Code `.jsonl`、Codex、Gemini CLI 等）
- 会话列表：标题、Agent 类型、项目路径、最后活跃时间
- 全文搜索：按标题/内容关键词查找历史会话
- 按 Agent 类型、项目路径过滤

#### 4.2 会话预览
- 点击会话查看消息内容（文本 + 工具调用标记）
- 虚拟滚动（大量消息不卡顿）
- 长内容折叠、搜索关键词高亮

#### 4.3 会话恢复
- 一键在终端中恢复会话：`claude --resume <session_id>` 等
- macOS：自动打开终端并执行恢复命令（支持 Terminal/iTerm2/Ghostty/Kitty 等）
- Windows/Linux：复制恢复命令到剪贴板
- 自动 `cd` 到项目目录后执行

#### 4.4 会话删除
- 单个/批量删除会话文件
- 路径遍历防护（canonicalize 校验）
- 删除确认对话框

## 技术方案

- **桌面框架**: Tauri 2 + React + TypeScript
- **样式**: TailwindCSS + shadcn/ui
- **后端**: Rust，复用 agent-proxy-rust + tokenless crate
- **数据库**: SQLite（配置单一事实源，成本记录、渠道配置、Agent 配置全部经由此处管理）
- **代理引擎**: agent-proxy-rust 作为 sidecar（按需启动），启动时弹出可用模型提示
- **平台**: macOS / Windows（Linux 后期支持）
- **API Key 存储**: 平台自适应密钥链（macOS Keychain / Windows DPAPI）
- **配置管理**: GUI SQLite 为唯一配置入口，tokenless 仅作为执行工具不独立决策

## Phase 规划

### Phase 1
- 1.1 厂商管理
- 1.2 模型管理
- 1.3 渠道管理
- 1.4 渠道健康监控
- 1.5 无感故障转移
- 1.6 系统托盘
- 1.7 切换日志
- 2.1 实时消费
- 2.2 项目报表
- 2.3 压缩节省
- 3.1 Agent Hook 安装
- 3.2 模型与渠道配置
- 4.1-4.4 会话管理

### Phase 2
- 2.4 人员消费分析
- 2.5 Agent 消费分析
- 3.3 Deep Link 导入
- 3.4 MCP/Skills/Prompts 管理
- 云同步

### Phase 3
- 5.1 IP 插件
- 5.2 PCDN 插件
- 5.3 插件框架 + 收益仪表盘

## 未来规划 (Phase 4+)

| 序号 | 建议 | 说明 |
|------|------|------|
| 1 | AI 成本优化建议 | 根据历史使用模式自动推荐最优渠道组合，降低用户决策成本 |
| 2 | 局域网团队代理共享 | 一人配渠全队共享，减少重复配置，支持统一策略下发 |
| 3 | WASM 沙箱插件 | Phase 3 IP/PCDN 插件跑在 wasmtime 沙箱中，限制文件/网络/系统调用权限，防窃密 |
| 4 | 插件市场 | 开放插件开发标准，第三方可上传，平台收益分成 |
| 5 | 移动端监控面板 | iOS/Android 轻量 App，查看渠道健康、实时消费、收益概览 |

## 与 cc-switch 的核心差异

| 维度 | cc-switch | 新产品 |
|------|----------|--------|
| 核心场景 | 供应商配置管理 | 代理运维控制台 |
| 故障转移 | 手动切换为主 | **自动无感切换 + 策略链** |
| 成本视角 | 全局用量统计 | **项目/人员/Agent 多维分析 + 压缩节省** |
| Agent 配置 | MCP/Skills 管理 | **Hook 一键安装 + 环境检测 + 模型映射** |
| 会话管理 | 有 | 有 |
| 系统托盘 | 有 | 有（+ 健康状态指示） |
| Deep Link | 有 | 有 |
| 独有能力 | 云同步、QuickJS 脚本 | 渠道策略链、压缩节省量化、跨 Agent 统一渠道 |
