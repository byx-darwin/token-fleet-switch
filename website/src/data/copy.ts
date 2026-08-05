export const copy = {
  en: {
    hero: {
      kicker: 'AI Coding Agent Operations Console',
      title: 'TokenFleet',
      subtitle: 'Unified management system for your AI coding agents - making them more reliable, cost-effective, and intelligent.',
      installCommand: 'curl -fsSL tokenfleet.dev/install.sh | sh',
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
          label: 'Start Console',
          command: 'tokenfleet switch start',
          output: '✓ TokenFleet Switch started on port 8080\n✓ Proxy server ready\n✓ Dashboard: http://localhost:8080',
        },
        {
          label: 'Compress',
          command: 'tokenless compress --strategy schema',
          output: 'Processing schema.json...\nOriginal: 12,450 tokens\nCompressed: 5,354 tokens\nSavings: 57%',
        },
        {
          label: 'Doctor',
          command: 'tokenfleet doctor',
          output: 'Checking environment...\n✓ Node.js 20.10.0\n✓ Rust 1.75.0\n✓ All dependencies installed\n✓ Configuration valid',
        },
      ],
    },
    install: {
      title: 'Ready to get started?',
      subtitle: 'Install TokenFleet in seconds',
      command: 'curl -fsSL tokenfleet.dev/install.sh | sh',
    },
  },
  'zh-CN': {
    hero: {
      kicker: 'AI 编码助手运维控制台',
      title: 'TokenFleet',
      subtitle: '统一的 AI 编码助手管理系统 - 让它们更可靠、更经济、更智能。',
      installCommand: 'curl -fsSL tokenfleet.dev/install.sh | sh',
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
          label: '启动控制台',
          command: 'tokenfleet switch start',
          output: '✓ TokenFleet Switch 已启动，端口 8080\n✓ 代理服务器就绪\n✓ 控制台：http://localhost:8080',
        },
        {
          label: '压缩',
          command: 'tokenless compress --strategy schema',
          output: '处理 schema.json...\n原始：12,450 tokens\n压缩后：5,354 tokens\n节省：57%',
        },
        {
          label: '检查',
          command: 'tokenfleet doctor',
          output: '检查环境...\n✓ Node.js 20.10.0\n✓ Rust 1.75.0\n✓ 所有依赖已安装\n✓ 配置有效',
        },
      ],
    },
    install: {
      title: '准备开始了吗？',
      subtitle: '秒级安装 TokenFleet',
      command: 'curl -fsSL tokenfleet.dev/install.sh | sh',
    },
  },
};
