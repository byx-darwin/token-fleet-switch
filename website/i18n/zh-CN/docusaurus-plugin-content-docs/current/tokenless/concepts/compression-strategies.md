---
sidebar_position: 1
---

# 压缩策略

Tokenless 通过 **8 种互补的压缩策略** 来减少令牌消耗。每种策略针对不同的浪费来源，并且它们可以叠加使用——通过 Tokenless 运行一个 agent 会同时应用多种策略。

## 策略概览

| # | 策略 | 节省 | 最适合 |
|---|----------|---------|----------|
| 1 | Schema 压缩 | ~57% | 描述冗长的 OpenAI tool 定义 |
| 2 | 响应压缩 | 26–78% | 带有 debug 字段的 JSON API 响应 |
| 3 | 智能格式路由器 | 30–60% | 均匀数组（TOON HRV） |
| 4 | TOON 编码 | 15–40% | 结构化数据 |
| 5 | 差分响应 | 最高 95% | 轮询模式（`git status` 等） |
| 6 | 预测缓存 | 接近零延迟 | 重复的相同输入 |
| 7 | 命令重写 | 60–90% | 通过 RTK 输出的 CLI 输出（70+ 个命令） |
| 8 | 工具就绪 | 减少重试浪费 | 缺失的工具依赖 |

## 1. Schema 压缩（~57%）

在发送给模型之前压缩 OpenAI Function Calling tool 定义。

它的作用：
- 移除 `title` 和 `examples` 字段
- 将描述截断为 **256 个字符**（函数级别）和 **160 个字符**（参数级别）
- 去除描述中的 markdown 格式
- 可选的令牌感知上限和枚举截断

```bash
# 单文件
tokenless compress-schema -f tool.json

# 标准输入
cat tool.json | tokenless compress-schema

# 批量模式（JSON 数组）
tokenless compress-schema -f tools.json --batch
```

## 2. 响应压缩（26–78%）

压缩 JSON API 和工具响应，让模型读取更少的令牌。

压缩规则：
- 丢弃 `debug`、`trace`、`stacktrace`、`logs` 字段
- 移除 `null` 值
- 移除空字符串 `""`、空数组 `[]`、空对象 `{}`
- 将字符串截断为 **512 个字符**
- 将数组截断为 **16 个元素**
- 将超过 **8 层** 的嵌套深度截断

```bash
tokenless compress-response -f response.json
curl -s https://api.example.com/data | tokenless compress-response
```

## 3. 智能格式路由器（30–60%）

根据 JSON 结构自动选择最佳的压缩格式。它会检查载荷（`JsonShape`：`top_type`、`field_count`、`max_depth`、`total_string_chars`）并从四种策略中选择一种：

| 策略 | 结构 |
|----------|-------|
| `ToonHrv` | 均匀数组（header-row-value 布局） |
| `EnhancedToon` | 一般的结构化对象 |
| `CjsonCompact` | 扁平 / 小型载荷 |
| `CompressorOnly` | 其他策略都不适用的任何内容 |

```bash
tokenless compress-auto -f input.json
cat input.json | tokenless compress-auto
```

## 4. TOON 编码（15–40%）

将 JSON 转换为紧凑的 TOON 文本格式，并支持还原：

```bash
echo '{"name":"Alice","age":30}' | tokenless compress-toon
# → name: Alice
# → age: 30

echo 'name: Alice\nage: 30' | tokenless decompress-toon
# → {"name":"Alice","age":30}
```

## 5. 差分响应（最高 95%） {#5-differential-response-up-to-95}

当工具的返回结果与上一次调用类似时（例如每 30 秒轮询一次 `git status`），Tokenless 只发送差异部分，而不是完整输出。

- 默认阈值：`TOKENLESS_DIFF_THRESHOLD=0.7`
- 当差异超过整体输出的这一比例时，回退到完整输出
- 真实场景基准：一个 10 KB 的响应仅发生小改动时可压缩至约 200 B（**约 95%** 节省）

## 6. 预测缓存（接近零延迟）

所有压缩、重写和编码操作都是纯函数——相同的输入总是产生相同的输出。一个以 **blake3 哈希** 为键的预测缓存（LRU map，O(1) 查找）可以在会话内跳过对重复输入的冗余计算。

- 默认容量：**512 个条目**（`TOKENLESS_CACHE_SIZE`）
- 设置 `TOKENLESS_CACHE_SIZE=0` 可禁用
- 实验模式关闭时同样被禁用

详见[预测缓存指南](../guides/predictive-cache.md)。

## 7. 命令重写（60–90%）

在 agent 读取之前通过 **RTK** 过滤 CLI 输出。shell 命令会被重写为对应的 RTK 等价命令，从而去除嘈杂的输出（表格、状态行、非必要列）。

```bash
tokenless rewrite "git status"
# → rtk git status

tokenless rewrite "cargo test && git push"
# → rtk cargo test && rtk git push
```

覆盖 **70+ 个命令**（git、kubectl、docker、npm、cargo、helm 等）。参见[命令重写指南](../guides/command-rewriting.md)。

## 8. 工具就绪（减少重试浪费）

在工具运行之前，Tokenless 会检查其依赖是否已安装。出现 `NOT_READY` 状态时会触发自动修复（或通过建议阻止该调用）——从而避免本会在重试中浪费令牌的失败运行。

覆盖 **6 类工具**：Shell、WebFetch、Read、Write、Git、Python。

```bash
tokenless env-check --tool Shell
tokenless env-check --all
tokenless env-check --tool Shell --fix   # auto-fix missing dependencies
```

## 基准（fixture 数据）

在 macOS arm64（Apple M 系列）上测得：

| 策略 | 输入 | 输出 | 节省 | % |
|----------|-------|--------|-------|---|
| Schema 压缩 | 962 B | 956 B | 6 B | 0.6% |
| 响应压缩 | 691 B | 402 B | 289 B | **41.8%** |
| Diff 响应 | 10 KB | ~200 B | ~9.8 KB | **~95%** |

节省情况会随输入大小和内容类型显著变化。描述较长的大型 schema 通常可节省 50–60%；而小 fixture（962 B）的描述较短，因此几乎不会发生截断。

## 实验模式

部分策略由实验模式开关控制，以保证默认安装的稳定性：

| 功能 | 需要实验模式 |
|---------|:---:|
| TUI 仪表盘 | 是 |
| MCP server | 是 |
| 语义压缩第 2 级（ONNX） | 是 |
| 格式路由器（自动压缩） | 是 |
| 增强 TOON 编码 | 是 |
| `hook diff`（统一 diff 响应） | 是 |
| 核心压缩（schema/response） | 始终可用 |
| 命令重写 | 始终可用 |
| 统计记录 | 始终可用 |

```bash
# 启用所有实验功能
tokenless stats experimental-on

# 禁用（回到仅核心功能）
tokenless stats experimental-off

# 查看当前状态
tokenless stats status
```

## 后续步骤

- [预测缓存](../guides/predictive-cache.md) —— 深入解析策略 6
- [命令重写](../guides/command-rewriting.md) —— 深入解析策略 7
- [MCP Server](../guides/mcp-server.md) —— 将这些策略以 MCP tools 的形式暴露
