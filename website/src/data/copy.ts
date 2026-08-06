export const copy = {
  en: {
    hero: {
      kicker: 'AI Coding Agent Operations Console',
      title: 'TokenFleet',
      subtitle: 'Unified management system for your AI coding agents - making them more reliable, cost-effective, and intelligent.',
      installCommand: 'git clone https://github.com/byx-darwin/token-fleet-switch.git',
      cta: {
        docs: 'Read the docs',
        github: 'GitHub',
      },
    },
    products: {
      title: 'TokenFleet Ecosystem',
      subtitle: 'Three powerful tools for AI development',
      switch: {
        name: 'TokenFleet Switch',
        description: 'AI Agent Operations Console',
        features: [
          'Seamless channel failover',
          'Multi-dimensional cost tracking',
          'One-click agent configuration',
          'Session management',
        ],
      },
      tokenless: {
        name: 'Tokenless',
        description: 'LLM Token Optimization Toolkit',
        features: [
          '8 compression strategies',
          '57-95% token savings',
          '13+ AI agent support',
          'Predictive cache',
        ],
      },
      llmBridge: {
        name: 'llm-bridge',
        description: 'Protocol Translation Layer',
        features: [
          'Bidirectional conversion',
          'Anthropic ↔ OpenAI',
          'SSE streaming support',
          'Zero data loss',
        ],
      },
    },
    features: {
      title: 'Core Features',
      failover: {
        title: 'Seamless Failover',
        description: 'Auto-switch between API providers on 429/5xx errors without changing model names. 99.9% uptime.',
      },
      costTracking: {
        title: 'Cost Tracking',
        description: 'Per-project, per-agent cost analysis with subscription vs metered breakdown.',
      },
      agentConfig: {
        title: 'Agent Configuration',
        description: 'One-click setup for 12+ AI agents: Claude Code, Cursor, Windsurf, and more.',
      },
      protocolTranslation: {
        title: 'Protocol Translation',
        description: 'Seamless conversion between Anthropic and OpenAI API formats with SSE streaming.',
      },
    },
    stats: {
      tokenSavings: '57-95% Token Savings',
      agentSupport: '13+ AI Agents',
      tests: '553+ Tests',
      license: 'MIT / Apache 2.0',
    },
    quickStart: {
      title: 'Quick Start',
      tabs: [
        {
          label: 'Start App',
          command: 'make dev',
          output: '✓ Tauri desktop app launching\n✓ Embedded proxy listening on 127.0.0.1:11837\n✓ Dashboard ready',
        },
        {
          label: 'Run Tests',
          command: 'cargo test --workspace',
          output: 'Running 553+ tests across 12 crates...\ntest result: ok. 553 passed\nAll tests passing',
        },
        {
          label: 'Build',
          command: 'cargo build -p token-fleet-switch-desktop --release',
          output: 'Compiling token-fleet-switch-desktop...\nFinished `release` profile\nBinary at target/release/',
        },
      ],
    },
    install: {
      title: 'Ready to get started?',
      subtitle: 'Clone the repo and run make dev',
      command: 'git clone https://github.com/byx-darwin/token-fleet-switch.git',
    },
  },
  'zh-CN': {
    hero: {
      kicker: 'AI 编码助手运维控制台',
      title: 'TokenFleet',
      subtitle: '统一的 AI 编码助手管理系统 - 让它们更可靠、更经济、更智能。',
      installCommand: 'git clone https://github.com/byx-darwin/token-fleet-switch.git',
      cta: {
        docs: '阅读文档',
        github: 'GitHub',
      },
    },
    products: {
      title: 'TokenFleet 生态系统',
      subtitle: '三个强大的 AI 开发工具',
      switch: {
        name: 'TokenFleet Switch',
        description: 'AI 助手运维控制台',
        features: [
          '无缝渠道故障转移',
          '多维度成本追踪',
          '一键 Agent 配置',
          '会话管理',
        ],
      },
      tokenless: {
        name: 'Tokenless',
        description: 'LLM Token 优化工具包',
        features: [
          '8 种压缩策略',
          '节省 57-95% token',
          '支持 13+ AI 助手',
          '预测性缓存',
        ],
      },
      llmBridge: {
        name: 'llm-bridge',
        description: '协议转换层',
        features: [
          '双向协议转换',
          'Anthropic ↔ OpenAI',
          'SSE 流式支持',
          '零数据丢失',
        ],
      },
    },
    features: {
      title: '核心特性',
      failover: {
        title: '无缝故障转移',
        description: '遇到 429/5xx 错误时自动切换 API 提供商，无需更改模型名称。99.9% 可用性。',
      },
      costTracking: {
        title: '成本追踪',
        description: '按项目、按 Agent 的成本分析，包含订阅与按量付费明细。',
      },
      agentConfig: {
        title: 'Agent 配置',
        description: '一键配置 12+ AI 助手：Claude Code、Cursor、Windsurf 等。',
      },
      protocolTranslation: {
        title: '协议转换',
        description: 'Anthropic 和 OpenAI API 格式之间的无缝转换，支持 SSE 流式传输。',
      },
    },
    stats: {
      tokenSavings: '节省 57-95% Token',
      agentSupport: '支持 13+ AI 助手',
      tests: '553+ 测试用例',
      license: 'MIT / Apache 2.0 开源',
    },
    quickStart: {
      title: '快速开始',
      tabs: [
        {
          label: '启动应用',
          command: 'make dev',
          output: '✓ Tauri 桌面应用启动中\n✓ 嵌入式代理监听 127.0.0.1:11837\n✓ 控制台就绪',
        },
        {
          label: '运行测试',
          command: 'cargo test --workspace',
          output: '运行 12 个 crate 的 553+ 测试...\ntest result: ok. 553 passed\n全部测试通过',
        },
        {
          label: '构建',
          command: 'cargo build -p token-fleet-switch-desktop --release',
          output: '正在编译 token-fleet-switch-desktop...\nFinished `release` profile\n二进制位于 target/release/',
        },
      ],
    },
    install: {
      title: '准备开始了吗？',
      subtitle: '克隆仓库并运行 make dev',
      command: 'git clone https://github.com/byx-darwin/token-fleet-switch.git',
    },
  },
};
