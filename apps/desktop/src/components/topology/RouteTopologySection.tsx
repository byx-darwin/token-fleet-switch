import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { GitBranch, Play, RotateCcw, Shield } from "lucide-react";
import { listModels, listProviders, listChannels, listChannelModels } from "../../invoke";
import type { Channel, Model, Provider, ChannelModelBinding } from "../../invoke";
import { ModelFlowRow } from "./ModelFlowRow";
import { ChannelDetailDrawer } from "./ChannelDetailDrawer";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";

interface ModelWithChannels {
  model: Model;
  channels: Channel[];
  providerName: string;
  providerId: string;
  bindings: Map<string, ChannelModelBinding>;
}

export default function RouteTopologySection(): React.JSX.Element {
  const { t } = useTranslation();
  const [data, setData] = useState<ModelWithChannels[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  // Accumulated failed channel IDs for cascading failover simulation
  const [failedChannelIds, setFailedChannelIds] = useState<string[]>([]);
  const [selectedChannel, setSelectedChannel] = useState<{
    channel: Channel;
    upstreamName: string;
    providerName: string;
  } | null>(null);

  // Filters
  const [selectedProviderId, setSelectedProviderId] = useState<string>("");
  const [selectedModelId, setSelectedModelId] = useState<string>("");

  const fetchData = useCallback(async () => {
    setLoading(true);
    try {
      // Fetch all data in parallel — avoids per-model API calls that may fail with model_id filter
      const [models, providers, allChannels, allBindings] = await Promise.all([
        listModels(),
        listProviders(),
        listChannels(),
        listChannelModels(),
      ]);

      const providerMap = new Map<string, Provider>(
        providers.map((p) => [p.id, p]),
      );

      // Build channel lookup: channelId → Channel
      const channelMap = new Map<string, Channel>();
      for (const ch of allChannels) {
        channelMap.set(ch.id, ch);
      }

      // Group channels by modelId using bindings
      const modelChannels = new Map<string, Channel[]>();
      const modelBindings = new Map<string, Map<string, ChannelModelBinding>>();
      for (const b of allBindings) {
        if (!channelMap.has(b.channelId)) continue;
        const channels = modelChannels.get(b.modelId) ?? [];
        const ch = channelMap.get(b.channelId)!;
        if (!channels.some((c) => c.id === ch.id)) {
          channels.push(ch);
        }
        modelChannels.set(b.modelId, channels);

        let bindingMap = modelBindings.get(b.modelId);
        if (!bindingMap) {
          bindingMap = new Map();
          modelBindings.set(b.modelId, bindingMap);
        }
        bindingMap.set(b.channelId, b);
      }

      // Build rows
      const rows: ModelWithChannels[] = [];
      for (const model of models) {
        const channels = modelChannels.get(model.id) ?? [];
        const provider = providerMap.get(model.providerId);
        const providerName = provider?.name ?? "Unknown";
        const bindings = modelBindings.get(model.id) ?? new Map();

        rows.push({ model, channels, providerName, providerId: model.providerId, bindings });
      }

      setData(rows);
      setError(null);
      // Default: select the first model that has channels, fallback to first model
      const firstWithChannels = rows.find((r) => r.channels.length > 0) ?? rows[0];
      if (firstWithChannels) {
        setSelectedProviderId(firstWithChannels.providerId);
        setSelectedModelId(firstWithChannels.model.id);
      }
    } catch (err) {
      console.error("Failed to load topology data:", err);
      setError(String(err));
    }
    setLoading(false);
  }, []);

  useEffect(() => {
    void fetchData();
  }, [fetchData]);

  // Derived: unique providers from data
  const providers = useMemo(() => {
    const seen = new Map<string, string>(); // providerId → providerName
    for (const row of data) {
      if (!seen.has(row.providerId)) {
        seen.set(row.providerId, row.providerName);
      }
    }
    return Array.from(seen.entries()).map(([id, name]) => ({ id, name }));
  }, [data]);

  // Derived: models for selected provider
  const filteredModels = useMemo(() => {
    return selectedProviderId
      ? data.filter((row) => row.providerId === selectedProviderId)
      : data;
  }, [data, selectedProviderId]);

  // Derived: rows to display (filtered by selected model)
  const displayedRows = useMemo(() => {
    if (!selectedModelId) return [];
    return data.filter((row) => row.model.id === selectedModelId);
  }, [data, selectedModelId]);

  const handleProviderChange = useCallback(
    (providerId: string) => {
      setSelectedProviderId(providerId);
      // Reset model selection when provider changes — pick first model of new provider
      const modelsOfProvider = data.filter((r) => r.providerId === providerId);
      const first = modelsOfProvider.find((r) => r.channels.length > 0) ?? modelsOfProvider[0];
      setSelectedModelId(first?.model.id ?? "");
    },
    [data],
  );

  const handleSimulateFailover = useCallback((): void => {
    const firstRow = displayedRows[0];
    if (!firstRow || firstRow.channels.length === 0) return;

    // Channels are already sorted by priority from the API.
    // We simulate cascading failure by priority order: fail P1, then P2, then P3...
    if (failedChannelIds.length >= firstRow.channels.length) {
      // All channels failed — restore
      setFailedChannelIds([]);
      return;
    }

    // Fail the next channel in priority order (skip already-failed)
    const nextToFail = firstRow.channels.find(
      (ch) => !failedChannelIds.includes(ch.id),
    );
    if (nextToFail) {
      setFailedChannelIds([...failedChannelIds, nextToFail.id]);
    }
  }, [displayedRows, failedChannelIds]);

  const handleChannelClick = useCallback(
    (channel: Channel, row: ModelWithChannels): void => {
      const binding = row.bindings.get(channel.id);
      setSelectedChannel({
        channel,
        upstreamName: binding?.upstreamName ?? "—",
        providerName: row.providerName,
      });
    },
    [],
  );

  const closeDrawer = useCallback((): void => {
    setSelectedChannel(null);
  }, []);

  // Empty / error state
  if (!loading && data.length === 0) {
    return (
      <section className="rounded-xl border border-border bg-card p-6">
        <div className="flex flex-col items-center py-8 text-muted-foreground">
          <Shield className="mb-3 h-8 w-8" />
          <p className="text-sm">
            {error != null
              ? "加载路由拓扑失败，请确认后端服务已启动。"
              : t("dashboard.topology.empty")}
          </p>
          {error != null && (
            <p className="mt-2 max-w-md text-center text-xs text-muted-foreground/60">{error}</p>
          )}
        </div>
      </section>
    );
  }

  return (
    <section className="rounded-xl border border-border bg-card p-5">
      {/* Header */}
      <div className="mb-4 flex items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <GitBranch className="h-4 w-4 text-muted-foreground shrink-0" />
          <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground shrink-0">
            {t("dashboard.topology.title")}
          </h3>
        </div>

        <div className="flex items-center gap-2">
          {/* Provider filter */}
          <Select value={selectedProviderId} onValueChange={handleProviderChange}>
            <SelectTrigger className="w-[140px] h-7 text-xs">
              <SelectValue placeholder="Select provider" />
            </SelectTrigger>
            <SelectContent>
              {providers.map((p) => (
                <SelectItem key={p.id} value={p.id}>
                  {p.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>

          {/* Model filter */}
          <Select value={selectedModelId} onValueChange={setSelectedModelId}>
            <SelectTrigger className="w-[180px] h-7 text-xs">
              <SelectValue placeholder="Select model" />
            </SelectTrigger>
            <SelectContent>
              {filteredModels.map((row) => (
                <SelectItem key={row.model.id} value={row.model.id}>
                  {row.model.clientName}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>

          {/* Failover button */}
          <Button
            type="button"
            onClick={handleSimulateFailover}
            disabled={displayedRows.length === 0}
            variant={failedChannelIds.length > 0 ? "secondary" : "default"}
            size="sm"
            className="h-7 text-xs shrink-0"
          >
            {failedChannelIds.length > 0 ? (
              <>
                <RotateCcw size={12} className="mr-1.5" />
                {t("dashboard.topology.restore")}
              </>
            ) : (
              <>
                <Play size={12} className="mr-1.5" />
                {t("dashboard.topology.simulateFailover")}
              </>
            )}
          </Button>
        </div>
      </div>

      {/* Flow rows */}
      {loading ? (
        <p className="py-4 text-center text-sm text-muted-foreground">{t("common.loading")}</p>
      ) : (
        <div className="space-y-4 overflow-x-auto">
          {displayedRows.map((row) => (
            <ModelFlowRow
              key={row.model.id}
              model={row.model}
              channels={row.channels}
              providerName={row.providerName}
              bindings={row.bindings}
              failedChannelIds={failedChannelIds}
              onChannelClick={(ch) => handleChannelClick(ch, row)}
            />
          ))}
        </div>
      )}

      {/* Detail drawer */}
      <ChannelDetailDrawer
        channel={selectedChannel?.channel ?? null}
        upstreamName={selectedChannel?.upstreamName ?? "—"}
        providerName={selectedChannel?.providerName ?? "—"}
        onClose={closeDrawer}
      />
    </section>
  );
}
