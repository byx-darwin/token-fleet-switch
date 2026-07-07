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
  },
} as const;
