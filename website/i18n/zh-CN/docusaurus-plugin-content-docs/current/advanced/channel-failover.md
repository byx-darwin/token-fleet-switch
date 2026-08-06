---
sidebar_position: 1
---

# 渠道故障转移

TokenFleet Switch 通过在 **渠道链** 上路由每个请求，并在渠道出现异常时自动进行故障转移，让您的 AI 代理在遭遇上游 API 故障时依然能够正常工作 —— 且不会改变您的代理所看到的模型名称。

本指南说明代理模式架构、故障转移触发条件、渠道链的排序方式，以及当 FlatFee 渠道的配额耗尽时会发生什么。

## 代理模式架构

在 **代理模式** 下，请求经由本地嵌入式代理流转，而不是直接发送给提供商：

```text
AI coding agent (Claude Code / Cursor / ...)
        │  HTTP to local proxy
        ▼
Local proxy (127.0.0.1:11837)
        │  auth → model router → protocol bridge → compression
        ▼
Channel chain (FlatFee first, then Metered)
        │
        ▼
Upstream API (Anthropic / OpenAI / DeepSeek / DashScope / ...)
```

代理默认监听 `127.0.0.1:11837`（可用 `TOKENFLEET_PROXY_PORT` 配置）。它使用本地生成的令牌验证请求、在您的各渠道之间路由，并在流转过程中将成本记录写入本地数据库。它作为由应用托管的持久化本地进程运行 —— 无需您自行启动或停止。

### 直连模式

在 **直连模式** 下，代理直接连接单个上游渠道，完全绕过代理。这便于调试单个提供商，且没有故障转移。有关如何为每个代理配置这两种模式，请参阅[助手配置指南](/switch/guides/agent-setup.md)。

## 模型映射

一个渠道将面向客户端的模型名称绑定到特定提供商的上游名称。由于映射是按渠道进行的，切换期间您的代理所看到的模型名称永远不会改变：

| 客户端名称 | 上游名称 | 渠道 | 计费 |
|-------------|---------------|---------|---------|
| `claude-sonnet` | `claude-sonnet-4-7` | Anthropic official | Metered |
| `claude-sonnet` | `anthropic.claude-sonnet-4-7` | DashScope coding plan | FlatFee |
| `deepseek-v4-flash` | `deepseek-v4-flash` | DeepSeek | Metered |

## 故障转移触发条件

故障转移由上游响应触发，这些响应表明某个渠道无法服务该请求：

- **429 Too Many Requests** —— 已达速率限制
- **5xx Server Error** —— 提供商端故障

当某个渠道失败时，路由器会前进到链中的下一个渠道。根据设计规范，一个渠道在连续 **3 次失败** 后被隔离，并进入 **60 秒冷却期**；5xx 响应会立即隔离渠道，而 429 响应会计入连续失败阈值。

冷却期间该渠道会被跳过；一旦恢复，它会再次被尝试，渠道链会自动切回。渠道健康状况以 **健康 / 冷却中 / 不可用** 呈现，**切换日志** 会记录每次切换的时间戳、原因以及源 → 目标渠道。

## 渠道优先级链

故障转移顺序即您的渠道链顺序。要更改它：

1. 打开**渠道**
2. 拖拽渠道以重新排序 —— 优先级更高的渠道会先被尝试

渠道配置更改通过热加载生效，因此重新排序或编辑渠道无需重启代理即可生效。已在处理中的进行中请求将继续使用它们开始时使用的配置。

默认策略是 **FlatFee 优先**：FlatFee（订阅 / 编码套餐）渠道排在 Metered（按量付费）渠道之前，以便先消耗订阅额度再产生按量计费支出。

## FlatFee 配额耗尽

FlatFee 渠道可以设置 **月度配额** 上限。当配额耗尽时，由该渠道配置的策略决定接下来发生什么：

- **回退到按量付费** —— 路由器跳过已耗尽的 FlatFee 渠道，并为相同模型使用 Metered 渠道
- **阻断** —— 该模型不再有任何请求被路由到该渠道；请求停止

配额策略与月度配额一起按渠道设置。结合优先级链，这使您可以同时控制使用*哪些*渠道，以及*预算用尽时会发生什么*。

## 另请参阅

- [TokenFleet Switch 介绍](/switch/intro.md) —— 产品概述
- [助手配置指南](/switch/guides/agent-setup.md) —— 代理模式与直连模式的设置
- [快速开始](/switch/getting-started/quick-start.md) —— 添加您的第一批渠道
- [成本优化](./cost-optimization.md) —— 计费模型与配额跟踪
