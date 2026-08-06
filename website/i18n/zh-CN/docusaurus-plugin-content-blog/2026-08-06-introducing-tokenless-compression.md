---
slug: introducing-tokenless-compression
title: "Tokenless 压缩入门：更少 Token，同样的工作"
authors:
  - name: byx-darwin
    url: https://github.com/byx-darwin
tags: [tokenless, compression, tokens, optimization]
date: 2026-08-06
---

AI 编程智能体的每次工具调用都有一笔隐形成本：你花费 token 把 schema、JSON 结果和嘈杂的 CLI 输出发送给模型。Tokenless 正是针对这笔成本下手的。它在你的智能体中安装两个钩子——一个 `PreToolUse` 钩子在命令执行前重写 shell 命令，另一个 `PostToolUse` 钩子在工具返回后压缩结果——全部在本地执行，**零额外 API 往返**。模型读到的 token 更少，而压缩本身从来不花你一分钱。

<!-- truncate -->

## 八种策略，一个工具包

Tokenless 整合了 **8 种互补的压缩策略**。每一种都针对不同的浪费来源，而且它们可以叠加，一次会话中即可同时应用多种策略。

**Schema 压缩（约 57%）。** 工具定义通常冗长。Tokenless 会移除 `title` 与 `examples`，把描述截断到函数级 256 字符、参数级 160 字符，并去掉 markdown 格式——让大型 OpenAI 函数调用 schema 平均减少约 **57%**。

**响应压缩（26–78%）。** JSON 响应携带模型并不需要的调试字段、null 值和空容器。Tokenless 会丢弃 `debug`、`trace`、`stacktrace` 和 `logs`，移除 `null` 值，并把字符串截断到 512 字符、数组截断到 16 项。典型节省在 **26–78%** 之间。

**差分响应（最高 95%）。** 当工具返回的结果与上一次调用相似时——例如每 30 秒轮询一次 `git status`——Tokenless 只发送差异。一个 10 KB 的响应在仅有微小变化时可压缩到约 200 字节，节省 **最高 95%**。当差异比例超过可配置阈值时会自动回退为完整输出。

**其余策略。** 智能格式路由器（30–60%）根据负载形态自动挑选最佳编码。TOON 编码（15–40%）把 JSON 转换为紧凑的文本格式。预测缓存（近零延迟）用 blake3 哈希的 LRU 跳过重复的压缩计算。命令重写（60–90%）通过 RTK 过滤 70+ 个命令的 CLI 输出。Tool Ready 则避免失败运行，从而省掉重试浪费的 token。

## 快速示例

安装并运行 Tokenless 只需几条命令：

```bash
cargo install tokenless
tokenless init
echo '{"debug":"removed","data":{"items":[1,2,3,4,5,6,7,8,9,10]}}' | tokenless compress-response
tokenless stats summary
```

执行 `init` 之后，每个 shell 命令都会被自动重写，每个响应都会被自动压缩。`tokenless stats` 会持续记录你的节省量，让你看到累计效果。

## 为什么本地处理很重要

压缩发生在你的机器上，在负载到达提供商之前完成。没有额外的 API 调用，没有为模型增加的延迟，也没有第三方接触到你的提示词或工具输出。所有操作都是输入的纯函数——相同的输入总是产生相同的压缩输出。

Tokenless 开箱即用地支持 13+ 个智能体，包括 Claude Code、Cursor、Windsurf、Cline、Gemini CLI 和 GitHub Copilot。试试[快速入门](/docs/tokenless/intro)，亲眼看看你的 token 开销如何下降。
