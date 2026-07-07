/** Query key factory for TanStack Query — ensures consistent cache keys across hooks. */
export const queryKeys = {
  providers: {
    all: ["providers"] as const,
    lists: () => [...queryKeys.providers.all, "list"] as const,
  },
  models: {
    all: ["models"] as const,
    lists: () => [...queryKeys.models.all, "list"] as const,
    byProvider: (providerId: string) =>
      [...queryKeys.models.all, "byProvider", providerId] as const,
  },
  channels: {
    all: ["channels"] as const,
    lists: () => [...queryKeys.channels.all, "list"] as const,
    detail: (id: string) => [...queryKeys.channels.all, "detail", id] as const,
    bindings: (channelId: string) =>
      [...queryKeys.channels.all, "bindings", channelId] as const,
    allBindings: ["channels", "allBindings"] as const,
  },
  settings: {
    all: ["settings"] as const,
  },
  proxy: {
    status: ["proxy", "status"] as const,
    authToken: ["proxy", "authToken"] as const,
  },
  app: {
    version: ["app", "version"] as const,
  },
  exceptionCollector: {
    projects: ["exceptionCollector", "projects"] as const,
    scanConfig: ["exceptionCollector", "scanConfig"] as const,
    ghInstalled: ["exceptionCollector", "ghInstalled"] as const,
  },
  agents: {
    all: ["agents"] as const,
    configs: ["agents", "configs"] as const,
    envCheck: (agent: string) => ["agents", "envCheck", agent] as const,
    binaries: ["agents", "binaries"] as const,
    claudeConfig: ["agents", "claudeConfig"] as const,
    codexConfig: ["agents", "codexConfig"] as const,
    modelAliases: ["agents", "modelAliases"] as const,
    savedConfig: (agent: string) => ["agents", "savedConfig", agent] as const,
  },
  cost: {
    projects: ["cost", "projects"] as const,
    report: (project: string, days: number) =>
      ["cost", "report", project, days] as const,
    savings: (project: string, days: number) =>
      ["cost", "savings", project, days] as const,
    trend: (project: string, days: number) =>
      ["cost", "trend", project, days] as const,
    modelRecords: (project: string, model: string, days: number) =>
      ["cost", "modelRecords", project, model, days] as const,
  },
  dashboard: {
    overview: ["dashboard", "overview"] as const,
    costTrend: (days: number) => ["dashboard", "costTrend", days] as const,
  },
} as const;
