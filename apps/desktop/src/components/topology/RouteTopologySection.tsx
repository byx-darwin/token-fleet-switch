import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { GitBranch, Play, RotateCcw, Shield } from "lucide-react";
import { listModels, listProviders, listChannels, listChannelModels } from "../../invoke";
import type { Channel, Model, Provider, ChannelModelBinding } from "../../invoke";
import { ModelFlowRow } from "./ModelFlowRow";
import { ChannelDetailDrawer } from "./ChannelDetailDrawer";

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
    console.log("[failover] clicked, displayedRows:", displayedRows.length, "failed:", failedChannelIds);
    const firstRow = displayedRows[0];
    if (!firstRow || firstRow.channels.length === 0) {
      console.log("[failover] no row or no channels");
      return;
    }

    // If all channels are already failed, restore everything
    if (failedChannelIds.length >= firstRow.channels.length) {
      console.log("[failover] all failed, restoring");
      setFailedChannelIds([]);
      return;
    }

    // Find the current primary (healthy, not yet failed)
    const nextPrimary = firstRow.channels.find(
      (ch) => ch.enabled && ch.healthStatus === "Healthy" && !failedChannelIds.includes(ch.id),
    );
    console.log("[failover] nextPrimary:", nextPrimary?.name, "channels:", firstRow.channels.map(c => ({name: c.name, enabled: c.enabled, health: c.healthStatus})));
    if (nextPrimary) {
      setFailedChannelIds([...failedChannelIds, nextPrimary.id]);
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
      <section className="rounded-xl border border-slate-800 bg-slate-900/60 p-6">
        <div className="flex flex-col items-center py-8 text-slate-500">
          <Shield className="mb-3 h-8 w-8" />
          <p className="text-sm">
            {error != null
              ? "加载路由拓扑失败，请确认后端服务已启动。"
              : t("dashboard.topology.empty")}
          </p>
          {error != null && (
            <p className="mt-2 max-w-md text-center text-xs text-slate-600">{error}</p>
          )}
        </div>
      </section>
    );
  }

  return (
    <section className="rounded-xl border border-slate-800 bg-slate-900/60 p-5">
      {/* Header */}
      <div className="mb-4 flex items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <GitBranch className="h-4 w-4 text-slate-400 shrink-0" />
          <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500 shrink-0">
            {t("dashboard.topology.title")}
          </h3>
        </div>

        <div className="flex items-center gap-2">
          {/* Provider filter */}
          <select
            value={selectedProviderId}
            onChange={(e) => handleProviderChange(e.target.value)}
            className="rounded-md border border-slate-700 bg-slate-800 px-2 py-1 text-xs text-slate-300"
          >
            {providers.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>

          {/* Model filter */}
          <select
            value={selectedModelId}
            onChange={(e) => setSelectedModelId(e.target.value)}
            className="rounded-md border border-slate-700 bg-slate-800 px-2 py-1 text-xs text-slate-300"
          >
            {filteredModels.map((row) => (
              <option key={row.model.id} value={row.model.id}>
                {row.model.clientName}
              </option>
            ))}
          </select>

          {/* Failover button */}
          <button
            type="button"
            onClick={handleSimulateFailover}
            disabled={displayedRows.length === 0}
            className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors shrink-0 ${
              failedChannelIds.length > 0
                ? "bg-emerald-600/20 text-emerald-400 hover:bg-emerald-600/30"
                : "bg-amber-600/20 text-amber-400 hover:bg-amber-600/30"
            } disabled:opacity-30`}
          >
            {failedChannelIds.length > 0 ? (
              <>
                <RotateCcw size={12} />
                {t("dashboard.topology.restore")}
              </>
            ) : (
              <>
                <Play size={12} />
                {t("dashboard.topology.simulateFailover")}
              </>
            )}
          </button>
        </div>
      </div>

      {/* Flow rows */}
      {loading ? (
        <p className="py-4 text-center text-sm text-slate-500">{t("common.loading")}</p>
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
