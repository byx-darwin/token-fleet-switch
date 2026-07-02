import { useTranslation } from "react-i18next";
import { useCallback, useEffect, useState } from "react";
import {
  RefreshCw,
  Shield,
  Wifi,
  FlaskConical,
  ChevronRight,
  Edit2,
  Save,
  Copy,
  Clock,
} from "lucide-react";
import {
  listProviders,
  listModels,
  listChannels,
  listChannelModels,
  updateChannelModel,
  createChannelModel,
  deleteChannelModel,
  updateChannel,
  testChannelConnection,
} from "../invoke";
import type {
  Provider,
  Model,
  Channel,
  ChannelModelBinding,
  Protocol,
  QuotaPolicy,
} from "../invoke";
import { useToast } from "../components/Toast";

type Tab = "models" | "channels";

const LS_SELECTED_CHANNEL = "tf_selectedChannelId";
const LS_SELECTED_MODEL = "tf_selectedModelId";

// ── 小型辅助组件 ──────────────────────────────────────────────────────────────

function Spinner(): React.JSX.Element {
  return <RefreshCw className="h-4 w-4 animate-spin text-slate-400" />;
}

/** 将 token 数量格式化为 K/M 后缀的可读形式 */
function formatContext(n: unknown): string {
  const v = Number(n ?? 0);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}K`;
  return v.toString();
}

function EmptyState({ message }: { message: string }): React.JSX.Element {
  return (
    <div className="flex flex-col items-center justify-center py-12 text-slate-500">
      <Shield className="mb-3 h-8 w-8" />
      <p className="text-sm">{message}</p>
    </div>
  );
}

/** 只读信息的小型药丸标签 */
function Badge({ children }: { children: React.ReactNode }): React.JSX.Element {
  return (
    <span className="inline-flex items-center rounded border border-slate-700 bg-slate-800 px-2 py-0.5 text-xs text-slate-400">
      {children}
    </span>
  );
}

// ── 内联表单字段（紧凑） ───────────────────────────────────────────────────────

function Field({
  label,
  children,
}: {
  label: string;
  children: React.ReactNode;
}): React.JSX.Element {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-xs font-medium text-slate-500">{label}</span>
      {children}
    </label>
  );
}

const inputClass =
  "w-full rounded border border-slate-700 bg-slate-900 px-2.5 py-1.5 text-sm text-slate-200 placeholder:text-slate-600 focus:border-brand-500 focus:outline-none focus:ring-1 focus:ring-brand-500";

const selectClass = inputClass;

// ── 页面主体 ──────────────────────────────────────────────────────────────────

/** 翻译健康状态枚举值 */
function tHealth(s: string, t: (k: string) => string): string {
  const map: Record<string, string> = {
    Healthy: t("channels.healthHealthy"),
    Degraded: t("channels.healthDegraded"),
    Cooldown: t("channels.healthCooldown"),
    Unavailable: t("channels.healthUnavailable"),
  };
  return map[s] ?? s;
}

/** 翻译协议枚举值 */
function tProtocol(s: string, t: (k: string) => string): string {
  const map: Record<string, string> = {
    AnthropicMessages: t("channels.protoAnthropicMessages"),
    OpenaiChat: t("channels.protoOpenaiChat"),
    OpenaiResponses: t("channels.protoOpenaiResponses"),
  };
  return map[s] ?? s;
}

/** 翻译计费类型枚举值 */
function tBilling(s: string, t: (k: string) => string): string {
  const map: Record<string, string> = {
    Metered: t("channels.billingMetered"),
    FlatFee: t("channels.billingFlatFee"),
  };
  return map[s] ?? s;
}

/** 翻译配额策略枚举值 */
function tQuotaPolicy(s: string, t: (k: string) => string): string {
  const map: Record<string, string> = {
    FallbackToMetered: t("channels.quotaFallbackToMetered"),
    Block: t("channels.quotaBlock"),
  };
  return map[s] ?? s;
}

function cacheGet<T>(key: string, fallback: T): T {
  const w = window as unknown as Record<string, unknown>;
  return (w[key] as T) ?? fallback;
}
function cacheSet(key: string, val: unknown): void {
  (window as unknown as Record<string, unknown>)[key] = val;
}

export default function ChannelPage(): React.JSX.Element {
  const { t } = useTranslation();
  const { addToast } = useToast();

  // ---- 数据 ----
  // 模块级缓存：页面切换时保留数据，避免重复请求
  const [providers, setProviders] = useState<Provider[]>(() =>
    cacheGet("tf_providers", [] as Provider[]),
  );
  const [models, setModels] = useState<Model[]>(() =>
    cacheGet("tf_models", [] as Model[]),
  );
  const [channels, setChannels] = useState<Channel[]>(() =>
    cacheGet("tf_channels", [] as Channel[]),
  );
  const [channelModels, setChannelModels] = useState<ChannelModelBinding[]>(
    () => cacheGet("tf_channelModels", [] as ChannelModelBinding[]),
  );
  const [selectedProvider, setSelectedProvider] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  // ---- 详情面板选中状态 ----
  const [selectedModelId, setSelectedModelId] = useState<string | null>(null);
  const [selectedChannelId, setSelectedChannelId] = useState<string | null>(
    null,
  );

  // 测试连接状态（testResults 供 Task 5 渲染结果 UI 使用）
  const [testingChannel, setTestingChannel] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<
    Record<
      string,
      {
        success: boolean;
        latencyMs: number;
        message: string;
        timestamp: Date;
      }
    >
  >({});

  const [focusModelId, setFocusModelId] = useState<string | null>(null); // model context when viewing a channel
  const [editingChannel, setEditingChannel] = useState(false);
  const [editingBinding, setEditingBinding] = useState(false);
  const [bindingEditForm, setBindingEditForm] = useState({
    priceInput: "",
    priceOutput: "",
    currency: "",
    protocol: "OpenaiChat" as Protocol,
    path: "",
    upstreamName: "",
  });
  const [showBindForm, setShowBindForm] = useState(false);
  const [deletingBindingId, setDeletingBindingId] = useState<string | null>(
    null,
  );
  const [bindForm, setBindForm] = useState({
    channelId: "",
    upstreamName: "",
    priceInput: "",
    priceOutput: "",
    currency: "CNY",
    protocol: "OpenaiChat" as Protocol,
    path: "",
  });
  const [channelEditForm, setChannelEditForm] = useState({
    name: "",
    priority: "",
    enabled: true,
    monthlyQuota: "",
    quotaPolicy: "FallbackToMetered" as QuotaPolicy,
    apiKeyRef: "",
  });

  // ---- 标签页 ----
  const [activeTab, setActiveTab] = useState<Tab>("channels");

  // ---- 数据请求 ----
  const fetchData = useCallback(async (showLoading: boolean) => {
    console.log("[ChannelPage] fetchData called, showLoading=", showLoading);
    if (showLoading) setLoading(true);
    try {
      const [p, m, c, cm] = await Promise.all([
        listProviders().catch((e) => {
          console.error("[ChannelPage] listProviders failed:", e);
          return [];
        }),
        listModels().catch((e) => {
          console.error("[ChannelPage] listModels failed:", e);
          return [];
        }),
        listChannels().catch((e) => {
          console.error("[ChannelPage] listChannels failed:", e);
          return [];
        }),
        listChannelModels().catch((e) => {
          console.error("[ChannelPage] listChannelModels failed:", e);
          return [];
        }),
      ]);
      console.log(
        "[ChannelPage] providers:",
        Array.isArray(p) ? p.length : typeof p,
        p,
      );
      console.log(
        "[ChannelPage] models:",
        Array.isArray(m) ? m.length : typeof m,
        m,
      );
      console.log(
        "[ChannelPage] channels:",
        Array.isArray(c) ? c.length : typeof c,
        c,
      );
      console.log(
        "[ChannelPage] channelModels:",
        Array.isArray(cm) ? cm.length : typeof cm,
        cm,
      );
      cacheSet("tf_providers", p);
      cacheSet("tf_models", m);
      cacheSet("tf_channels", c);
      cacheSet("tf_channelModels", cm);
      setProviders(p);
      setModels(m);
      setChannels(c);
      setChannelModels(cm);
    } catch (e) {
      console.error("[ChannelPage] fetchData error:", e);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    const hasCache =
      cacheGet("tf_providers", null) && cacheGet("tf_channels", null);
    console.log("[ChannelPage] useEffect, hasCache=", hasCache);
    void fetchData(!hasCache);
  }, [fetchData]);

  // ── 默认选中：从 localStorage 恢复，否则选择第一项 ──────

  useEffect(() => {
    if (channels.length === 0) return;
    const currentValid =
      selectedChannelId && channels.some((c) => c.id === selectedChannelId);
    if (currentValid) return;
    const saved = localStorage.getItem(LS_SELECTED_CHANNEL);
    const savedValid = saved && channels.some((c) => c.id === saved);
    setSelectedChannelId(savedValid ? saved : channels[0].id);
  }, [channels, selectedChannelId]);

  useEffect(() => {
    if (models.length === 0) return;
    const currentValid =
      selectedModelId && models.some((m) => m.id === selectedModelId);
    if (currentValid) return;
    const saved = localStorage.getItem(LS_SELECTED_MODEL);
    const savedValid = saved && models.some((m) => m.id === saved);
    setSelectedModelId(savedValid ? saved : models[0].id);
  }, [models, selectedModelId]);

  // ---- 操作处理 ----
  const handleTestChannel = async (id: string): Promise<void> => {
    setTestingChannel(id);
    try {
      const result = await testChannelConnection(id);
      const entry = {
        success: result.success,
        latencyMs: result.latencyMs,
        message: result.message,
        timestamp: new Date(),
      };
      setTestResults((prev) => ({ ...prev, [id]: entry }));

      if (result.success) {
        addToast("success", `连接成功 — ${result.message}`);
      } else {
        addToast("error", `测试失败 — ${result.message}`);
      }

      await fetchData(false);
    } catch (e) {
      const msg = typeof e === "string" ? e : "Unknown error";
      setTestResults((prev) => ({
        ...prev,
        [id]: {
          success: false,
          latencyMs: 0,
          message: msg,
          timestamp: new Date(),
        },
      }));
      addToast("error", `测试失败 — ${msg}`);
    } finally {
      setTestingChannel(null);
    }
  };

  const handleStartEditChannel = (): void => {
    if (!selectedChannel) return;
    setChannelEditForm({
      name: selectedChannel.name,
      priority: String(selectedChannel.priority),
      enabled: selectedChannel.enabled,
      monthlyQuota: selectedChannel.monthlyQuota
        ? String(selectedChannel.monthlyQuota)
        : "",
      quotaPolicy: selectedChannel.quotaPolicy,
      apiKeyRef: selectedChannel.apiKeyRef,
    });
    setEditingChannel(true);
  };

  const handleSaveChannel = async (): Promise<void> => {
    if (!selectedChannel) return;
    const priority =
      parseInt(channelEditForm.priority, 10) || selectedChannel.priority;
    const monthlyQuota = channelEditForm.monthlyQuota
      ? parseInt(channelEditForm.monthlyQuota, 10)
      : undefined;
    await updateChannel({
      id: selectedChannel.id,
      name: channelEditForm.name.trim() || selectedChannel.name,
      enabled: channelEditForm.enabled,
      priority,
      ...(monthlyQuota !== undefined && { monthlyQuota }),
      quotaPolicy: channelEditForm.quotaPolicy,
      apiKeyRef: channelEditForm.apiKeyRef,
    });
    setEditingChannel(false);
    await fetchData(false);
  };

  // 过滤后的模型列表
  const visibleModels = selectedProvider
    ? models.filter((m) => m.providerId === selectedProvider)
    : models;

  // 详情面板的派生数据
  const selectedModel = models.find((m) => m.id === selectedModelId) ?? null;
  const modelChannels = selectedModelId
    ? channels.filter((c) =>
        channelModels.some(
          (cm) => cm.channelId === c.id && cm.modelId === selectedModelId,
        ),
      )
    : [];
  const selectedChannel =
    channels.find((c) => c.id === selectedChannelId) ?? null;
  const channelBoundModels = selectedChannel
    ? channelModels.filter((cm) => cm.channelId === selectedChannel.id)
    : [];
  const focusModelBinding = focusModelId
    ? (channelModels.find(
        (cm) =>
          cm.channelId === selectedChannel?.id && cm.modelId === focusModelId,
      ) ?? null)
    : null;
  const focusModel = focusModelBinding
    ? (models.find((m) => m.id === focusModelBinding.modelId) ?? null)
    : null;
  const channelModel: Model | null =
    focusModel ??
    (channelBoundModels.length > 0
      ? (models.find((m) => m.id === channelBoundModels[0].modelId) ?? null)
      : null);
  const channelProvider: Provider | null = channelModel
    ? (providers.find((p) => p.id === channelModel.providerId) ?? null)
    : null;

  // ── 详情面板内容 ─────────────────────────────────────────────────────────

  /** 渲染模型详情面板（模型信息 + 关联渠道） */
  function renderModelDetail(): React.JSX.Element | null {
    if (!selectedModel) return null;
    const provider = providers.find((p) => p.id === selectedModel.providerId);

    return (
      <div className="p-4 space-y-4">
        {/* 模型信息 */}
        <div>
          <h3 className="text-base font-semibold">
            {selectedModel.clientName}
          </h3>
          <p className="text-xs text-slate-400">
            {provider?.name ?? "Unknown"} &middot; {t("channels.contextWindow")}
            : {formatContext(selectedModel.contextWindow)}
          </p>
        </div>

        <div className="grid grid-cols-2 gap-3">
          <DetailItem label={t("channels.inputPrice") ?? "Input $/M"}>
            {selectedModel.currency === "CNY" ? "¥" : "$"}
            {Number(selectedModel.priceInput).toFixed(2)}
          </DetailItem>
          <DetailItem label={t("channels.outputPrice") ?? "Output $/M"}>
            {selectedModel.currency === "CNY" ? "¥" : "$"}
            {Number(selectedModel.priceOutput).toFixed(2)}
          </DetailItem>
          <DetailItem label={t("channels.currency") ?? "Currency"}>
            {selectedModel.currency}
          </DetailItem>
          <DetailItem label={t("channels.contextWindow") ?? "Context"}>
            {selectedModel.contextWindow.toLocaleString()}
          </DetailItem>
        </div>

        {/* 该模型的关联渠道 */}
        <div>
          <div className="flex items-center justify-between mb-2">
            <p className="text-xs font-medium text-slate-400">
              {t("channels.modelChannels") ?? "Channels"} (
              {modelChannels.length})
            </p>
            <button
              onClick={() => {
                setShowBindForm(!showBindForm);
                if (!showBindForm) {
                  const ch = channels.find(
                    (c) =>
                      !channelModels.some(
                        (cm) =>
                          cm.channelId === c.id &&
                          cm.modelId === selectedModel.id,
                      ),
                  );
                  setBindForm({
                    channelId: ch?.id ?? "",
                    upstreamName: selectedModel.clientName,
                    priceInput: String(selectedModel.priceInput),
                    priceOutput: String(selectedModel.priceOutput),
                    currency: selectedModel.currency,
                    protocol: "OpenaiChat" as Protocol,
                    path: "/v1/chat/completions",
                  });
                }
              }}
              className="rounded p-1 text-slate-500 hover:bg-slate-800 hover:text-brand-400 text-lg leading-none"
            >
              +
            </button>
          </div>
          {showBindForm && (
            <div className="mb-3 rounded-lg border border-brand-500/30 bg-brand-600/5 p-3 space-y-2">
              <Field label="Channel">
                <select
                  className={selectClass}
                  value={bindForm.channelId}
                  onChange={(e) => {
                    const c = channels.find((ch) => ch.id === e.target.value);
                    setBindForm((f) => ({
                      ...f,
                      channelId: e.target.value,
                      protocol: c
                        ? (() => {
                            try {
                              const arr = JSON.parse(c.protocols || "[]");
                              return arr[0]?.protocol ?? "OpenaiChat";
                            } catch {
                              return "OpenaiChat" as Protocol;
                            }
                          })()
                        : f.protocol,
                      path: c
                        ? (() => {
                            try {
                              const arr = JSON.parse(c.protocols || "[]");
                              return arr[0]?.path ?? "";
                            } catch {
                              return "";
                            }
                          })()
                        : f.path,
                    }));
                  }}
                >
                  <option value="">--</option>
                  {channels
                    .filter(
                      (c) =>
                        !channelModels.some(
                          (cm) =>
                            cm.channelId === c.id &&
                            cm.modelId === selectedModel.id,
                        ),
                    )
                    .map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                </select>
              </Field>
              <Field label="Upstream">
                <input
                  className={inputClass}
                  value={bindForm.upstreamName}
                  onChange={(e) =>
                    setBindForm((f) => ({ ...f, upstreamName: e.target.value }))
                  }
                />
              </Field>
              <div className="grid grid-cols-3 gap-2">
                <Field label="Input $/M">
                  <input
                    className={inputClass}
                    type="number"
                    step="any"
                    value={bindForm.priceInput}
                    onChange={(e) =>
                      setBindForm((f) => ({ ...f, priceInput: e.target.value }))
                    }
                  />
                </Field>
                <Field label="Output $/M">
                  <input
                    className={inputClass}
                    type="number"
                    step="any"
                    value={bindForm.priceOutput}
                    onChange={(e) =>
                      setBindForm((f) => ({
                        ...f,
                        priceOutput: e.target.value,
                      }))
                    }
                  />
                </Field>
                <Field label="Currency">
                  <select
                    className={selectClass}
                    value={bindForm.currency}
                    onChange={(e) =>
                      setBindForm((f) => ({ ...f, currency: e.target.value }))
                    }
                  >
                    <option value="CNY">CNY</option>
                    <option value="USD">USD</option>
                  </select>
                </Field>
              </div>
              <div className="flex justify-end gap-2">
                <button
                  onClick={() => setShowBindForm(false)}
                  className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-400 hover:text-slate-200"
                >
                  {t("common.cancel")}
                </button>
                <button
                  onClick={handleBindChannel}
                  disabled={!bindForm.channelId}
                  className="rounded-lg bg-brand-600 px-4 py-1.5 text-sm font-medium text-white hover:bg-brand-700 disabled:opacity-40"
                >
                  {t("common.create")}
                </button>
              </div>
            </div>
          )}
          {modelChannels.length === 0 ? (
            <div className="rounded-lg border border-slate-800 bg-slate-900/60 px-4 py-6 text-center text-sm text-slate-500">
              {t("channels.noChannelsForModel") ?? "No channels configured"}
            </div>
          ) : (
            <div className="space-y-1.5">
              {modelChannels
                .sort((a, b) => {
                  const o: Record<string, number> = {
                    Healthy: 0,
                    Degraded: 1,
                    Cooldown: 2,
                    Unavailable: 3,
                  };
                  return (
                    (o[a.healthStatus] ?? 0) - (o[b.healthStatus] ?? 0) ||
                    a.priority - b.priority
                  );
                })
                .map((ch) => (
                  <button
                    key={ch.id}
                    onClick={() => {
                      setSelectedChannelId(ch.id);
                      setFocusModelId(selectedModel?.id ?? null);
                    }}
                    className={`w-full rounded-lg border px-3 py-2.5 text-left transition-colors hover:bg-slate-800/40 ${
                      selectedChannelId === ch.id
                        ? "border-brand-500/50 bg-brand-600/10"
                        : "border-slate-800 bg-slate-900/50"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <span className="text-sm font-medium">{ch.name}</span>
                      <div className="flex items-center gap-2">
                        {ch.healthStatus === "Healthy" && (
                          <Wifi className="h-3 w-3 text-emerald-400" />
                        )}
                        {ch.healthStatus === "Degraded" && (
                          <Wifi className="h-3 w-3 text-amber-400" />
                        )}
                        {ch.healthStatus === "Cooldown" && (
                          <Wifi className="h-3 w-3 text-orange-400" />
                        )}
                        {ch.healthStatus === "Unavailable" && (
                          <Wifi className="h-3 w-3 text-red-400" />
                        )}
                        {deletingBindingId === ch.id ? (
                          <span className="flex items-center gap-1">
                            <span className="text-[10px] text-red-400">
                              {t("common.delete")}?
                            </span>
                            <span
                              onClick={(e) => {
                                e.stopPropagation();
                                void deleteChannelModel(
                                  ch.id,
                                  selectedModel!.id,
                                ).then(() => {
                                  setDeletingBindingId(null);
                                  void fetchData(false);
                                });
                              }}
                              className="cursor-pointer text-red-400 text-xs font-bold"
                            >
                              &#10003;
                            </span>
                            <span
                              onClick={(e) => {
                                e.stopPropagation();
                                setDeletingBindingId(null);
                              }}
                              className="cursor-pointer text-slate-500 text-xs"
                            >
                              &#10007;
                            </span>
                          </span>
                        ) : (
                          <span
                            onClick={(e) => {
                              e.stopPropagation();
                              setDeletingBindingId(ch.id);
                            }}
                            className="cursor-pointer rounded p-0.5 text-slate-500 hover:text-red-400 text-xs leading-none"
                          >
                            &times;
                          </span>
                        )}
                        <ChevronRight className="h-3.5 w-3.5 text-slate-600" />
                      </div>
                    </div>
                    <div className="mt-0.5 flex items-center gap-2 text-xs text-slate-500">
                      <span>{tProtocol(ch.protocol, t)}</span>
                      <span>&middot;</span>
                      <span>P{ch.priority}</span>
                      <span>&middot;</span>
                      <span className="truncate">{ch.baseUrl}</span>
                    </div>
                  </button>
                ))}
            </div>
          )}
        </div>
      </div>
    );
  }

  const handleSaveBinding = async (): Promise<void> => {
    if (!selectedChannel || !focusModelBinding) return;
    const pi = parseFloat(bindingEditForm.priceInput);
    const po = parseFloat(bindingEditForm.priceOutput);
    const newProtocols = JSON.stringify([
      { protocol: bindingEditForm.protocol, path: bindingEditForm.path },
    ]);
    await updateChannelModel({
      channelId: selectedChannel.id,
      modelId: focusModelBinding.modelId,
      ...(pi && { priceInput: pi }),
      ...(po && { priceOutput: po }),
      currency: bindingEditForm.currency,
      protocols: newProtocols,
      upstreamName:
        (bindingEditForm.upstreamName || focusModel?.clientName) ?? "",
    });
    setEditingBinding(false);
    await fetchData(false);
  };

  const handleBindChannel = async (): Promise<void> => {
    if (!selectedModel || !bindForm.channelId) return;
    const protocols = JSON.stringify([
      { protocol: bindForm.protocol, path: bindForm.path },
    ]);
    await createChannelModel({
      channelId: bindForm.channelId,
      modelId: selectedModel.id,
      upstreamName: bindForm.upstreamName || selectedModel.clientName,
      priceInput: parseFloat(bindForm.priceInput) || 0,
      priceOutput: parseFloat(bindForm.priceOutput) || 0,
      currency: bindForm.currency,
      protocols,
    });
    setShowBindForm(false);
    await fetchData(false);
  };

  /** 渲染渠道-模型绑定详情（独立于渠道详情，从模型标签页进入） */
  function renderBindingDetail(): React.JSX.Element | null {
    if (!selectedChannel || !focusModelBinding || !focusModel) return null;

    const protocols: { protocol: string; path: string }[] = (() => {
      try {
        return JSON.parse(focusModelBinding.protocols || "[]");
      } catch {
        return [];
      }
    })();

    return (
      <div className="p-4 space-y-4">
        <div className="flex items-center justify-between">
          <p className="text-xs text-slate-500 uppercase tracking-wider">
            {t("channels.bindingDetail") ?? "Channel-Model Binding"}
          </p>
          <button
            onClick={() => {
              const p = (() => {
                try {
                  const arr = JSON.parse(
                    focusModelBinding.protocols || "[]",
                  ) as { protocol: Protocol; path: string }[];
                  const r = arr[0];
                  return r
                    ? { protocol: r.protocol, path: r.path }
                    : {
                        protocol: "OpenaiChat" as Protocol,
                        path: "/v1/chat/completions",
                      };
                } catch {
                  return {
                    protocol: "OpenaiChat" as Protocol,
                    path: "/v1/chat/completions",
                  };
                }
              })();
              setBindingEditForm({
                priceInput: String(focusModelBinding.priceInput),
                priceOutput: String(focusModelBinding.priceOutput),
                currency: focusModelBinding.currency,
                protocol: p.protocol,
                path: p.path,
                upstreamName:
                  focusModelBinding.upstreamName || focusModel.clientName,
              });
              setEditingBinding(!editingBinding);
            }}
            className="rounded-lg border border-slate-700 p-1.5 text-slate-500 hover:bg-slate-800 hover:text-brand-400"
          >
            {editingBinding ? (
              <Save className="h-3.5 w-3.5" />
            ) : (
              <Edit2 className="h-3.5 w-3.5" />
            )}
          </button>
        </div>
        {editingBinding && (
          <div className="space-y-3 rounded-lg border border-brand-500/30 bg-brand-600/5 p-3">
            <Field label={t("channels.upstreamName")}>
              <input
                className={inputClass}
                value={bindingEditForm.upstreamName}
                onChange={(e) =>
                  setBindingEditForm((f) => ({
                    ...f,
                    upstreamName: e.target.value,
                  }))
                }
                placeholder={focusModel.clientName}
              />
            </Field>
            <Field label={t("channels.inputPrice") ?? "Input $/M"}>
              <input
                className={inputClass}
                type="number"
                step="any"
                value={bindingEditForm.priceInput}
                onChange={(e) =>
                  setBindingEditForm((f) => ({
                    ...f,
                    priceInput: e.target.value,
                  }))
                }
              />
            </Field>
            <Field label={t("channels.outputPrice") ?? "Output $/M"}>
              <input
                className={inputClass}
                type="number"
                step="any"
                value={bindingEditForm.priceOutput}
                onChange={(e) =>
                  setBindingEditForm((f) => ({
                    ...f,
                    priceOutput: e.target.value,
                  }))
                }
              />
            </Field>
            <Field label={t("channels.currency") ?? "Currency"}>
              <select
                className={selectClass}
                value={bindingEditForm.currency}
                onChange={(e) =>
                  setBindingEditForm((f) => ({
                    ...f,
                    currency: e.target.value,
                  }))
                }
              >
                <option value="USD">USD</option>
                <option value="CNY">CNY</option>
              </select>
            </Field>
            <Field label={t("channels.protocolLabel")}>
              {(() => {
                const chProts: { protocol: Protocol; path: string }[] = (() => {
                  try {
                    return JSON.parse(selectedChannel.protocols || "[]");
                  } catch {
                    return [];
                  }
                })();
                if (chProts.length === 0)
                  return <input className={inputClass} readOnly value="--" />;
                return (
                  <select
                    className={selectClass}
                    value={bindingEditForm.protocol}
                    onChange={(e) => {
                      const proto = e.target.value as Protocol;
                      const match = chProts.find((p) => p.protocol === proto);
                      setBindingEditForm((f) => ({
                        ...f,
                        protocol: proto,
                        path: match?.path ?? "",
                      }));
                    }}
                  >
                    {chProts.map((p, i) => (
                      <option key={i} value={p.protocol}>
                        {tProtocol(p.protocol, t)} ({p.path})
                      </option>
                    ))}
                  </select>
                );
              })()}
            </Field>
            <div className="flex justify-end gap-2">
              <button
                onClick={() => setEditingBinding(false)}
                className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-400 hover:text-slate-200"
              >
                {t("common.cancel")}
              </button>
              <button
                onClick={handleSaveBinding}
                className="inline-flex items-center gap-1.5 rounded-lg bg-brand-600 px-4 py-1.5 text-sm font-medium text-white hover:bg-brand-700"
              >
                <Save className="h-3.5 w-3.5" />
                {t("common.save")}
              </button>
            </div>
          </div>
        )}
        {/* 模型信息 */}
        <div>
          <h3 className="text-base font-semibold">{focusModel.clientName}</h3>
          {focusModelBinding.upstreamName && (
            <p className="text-xs text-slate-500 mt-0.5">
              {t("channels.upstream")}: {focusModelBinding.upstreamName}
            </p>
          )}
        </div>

        {/* 渠道链接 */}
        <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3">
          <div className="flex items-center justify-between">
            <span className="text-xs text-slate-400">
              {t("channels.channels")}
            </span>
            <span className="text-sm text-slate-200">
              {selectedChannel.name}
            </span>
          </div>
        </div>

        {/* 协议信息 */}
        <div>
          <p className="mb-1 text-xs font-medium text-slate-400">
            {t("channels.connection")}
          </p>
          <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3 space-y-1">
            <div className="flex items-center justify-between text-xs">
              <span className="text-slate-500">
                {protocols[0] ? tProtocol(protocols[0].protocol, t) : "--"}
              </span>
              <span className="font-mono text-slate-300">
                {protocols[0]?.path ?? "--"}
              </span>
            </div>
            <div className="flex items-center justify-between text-xs pt-1 border-t border-slate-800">
              <span className="text-slate-500">Base URL</span>
              <span className="font-mono text-slate-300 truncate max-w-[200px]">
                {selectedChannel.baseUrl}
              </span>
            </div>
          </div>
        </div>

        {/* 定价信息 */}
        <div>
          <p className="mb-1 text-xs font-medium text-slate-400">
            {t("cost.costColumn") ?? "Pricing"}
          </p>
          <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3 space-y-2">
            <DetailItem label={t("channels.inputPrice") ?? "Input $/M"}>
              {focusModelBinding.currency === "CNY" ? "¥" : "$"}
              {Number(focusModelBinding.priceInput).toFixed(2)}
            </DetailItem>
            <DetailItem label={t("channels.outputPrice") ?? "Output $/M"}>
              {focusModelBinding.currency === "CNY" ? "¥" : "$"}
              {Number(focusModelBinding.priceOutput).toFixed(2)}
            </DetailItem>
            <DetailItem label={t("channels.currency") ?? "Currency"}>
              {focusModelBinding.currency}
            </DetailItem>
          </div>
        </div>
      </div>
    );
  }

  /** 渲染渠道详情面板（完整配置） */
  function renderChannelDetail(): React.JSX.Element | null {
    if (!selectedChannel) return null;

    if (editingChannel) {
      return (
        <div className="p-4 space-y-4">
          {/* 编辑模式标题 */}
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-base font-semibold">
                {t("channels.editChannel") ?? "Edit Channel"}
              </h3>
              <p className="text-xs text-slate-400">{selectedChannel.name}</p>
            </div>
            <button
              onClick={() => setEditingChannel(false)}
              className="rounded-lg border border-slate-700 px-3 py-1.5 text-xs text-slate-400 transition-colors hover:text-slate-200"
            >
              {t("common.cancel")}
            </button>
          </div>

          {/* 可编辑字段 */}
          <div className="space-y-3">
            <Field label={t("channels.formName")}>
              <input
                className={inputClass}
                value={channelEditForm.name}
                onChange={(e) =>
                  setChannelEditForm((f) => ({ ...f, name: e.target.value }))
                }
              />
            </Field>
            <Field label={t("channels.apiKeyRef")}>
              <input
                className={inputClass}
                value={channelEditForm.apiKeyRef}
                onChange={(e) =>
                  setChannelEditForm((f) => ({
                    ...f,
                    apiKeyRef: e.target.value,
                  }))
                }
                placeholder="sk-..."
              />
            </Field>
            <div className="grid grid-cols-2 gap-3">
              <Field label={t("channels.priority")}>
                <input
                  className={inputClass}
                  type="number"
                  min={1}
                  value={channelEditForm.priority}
                  onChange={(e) =>
                    setChannelEditForm((f) => ({
                      ...f,
                      priority: e.target.value,
                    }))
                  }
                />
              </Field>
              <Field label={t("channels.monthlyQuota")}>
                <input
                  className={inputClass}
                  type="number"
                  min={0}
                  placeholder={t("channels.unlimited")}
                  value={channelEditForm.monthlyQuota}
                  onChange={(e) =>
                    setChannelEditForm((f) => ({
                      ...f,
                      monthlyQuota: e.target.value,
                    }))
                  }
                />
              </Field>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <Field label={t("channels.enabled")}>
                <select
                  className={selectClass}
                  value={String(channelEditForm.enabled)}
                  onChange={(e) =>
                    setChannelEditForm((f) => ({
                      ...f,
                      enabled: e.target.value === "true",
                    }))
                  }
                >
                  <option value="true">{t("channels.yes")}</option>
                  <option value="false">{t("channels.no")}</option>
                </select>
              </Field>
              <Field label={t("channels.quotaPolicy")}>
                <select
                  className={selectClass}
                  value={channelEditForm.quotaPolicy}
                  onChange={(e) =>
                    setChannelEditForm((f) => ({
                      ...f,
                      quotaPolicy: e.target.value as QuotaPolicy,
                    }))
                  }
                >
                  <option value="FallbackToMetered">FallbackToMetered</option>
                  <option value="Block">Block</option>
                </select>
              </Field>
            </div>
          </div>

          {/* 只读信息 */}
          <div className="rounded-lg border border-slate-800 bg-slate-900/60 p-3 space-y-2">
            <div className="text-xs">
              <span className="text-slate-500">{t("channels.baseUrl")}: </span>
              <span className="font-mono text-slate-300 break-all">
                {selectedChannel.baseUrl || t("channels.none")}
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2 text-xs">
              <div>
                <span className="text-slate-500">
                  {t("channels.protocolLabel")}:{" "}
                </span>
                <span className="text-slate-300">
                  {tProtocol(selectedChannel.protocol, t)}
                </span>
              </div>
              <div>
                <span className="text-slate-500">
                  {t("channels.billingLabel")}:{" "}
                </span>
                <span className="text-slate-300">
                  {tBilling(selectedChannel.billingType, t)}
                </span>
              </div>
            </div>
          </div>

          {/* 保存按钮 */}
          <div className="flex justify-end gap-2 pt-2 border-t border-slate-800">
            <button
              onClick={() => setEditingChannel(false)}
              className="rounded-lg border border-slate-700 px-4 py-1.5 text-sm text-slate-400 transition-colors hover:text-slate-200"
            >
              {t("common.cancel")}
            </button>
            <button
              onClick={handleSaveChannel}
              className="inline-flex items-center gap-1.5 rounded-lg bg-brand-600 px-4 py-1.5 text-sm font-medium text-white transition-colors hover:bg-brand-700"
            >
              <Save className="h-3.5 w-3.5" />
              {t("common.save")}
            </button>
          </div>
        </div>
      );
    }

    return (
      <div className="p-4 space-y-4">
        {/* 标题栏 */}
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-base font-semibold">{selectedChannel.name}</h3>
            <p className="text-xs text-slate-400">
              {channelProvider?.name ??
                channelModel?.providerId ??
                t("channels.unknown")}{" "}
              /{" "}
              {channelModel?.clientName ??
                t("channels.unknown") ??
                t("channels.unknown")}
            </p>
          </div>
          <button
            onClick={handleStartEditChannel}
            className="rounded-lg border border-slate-700 p-1.5 text-slate-500 transition-colors hover:bg-slate-800 hover:text-brand-400"
          >
            <Edit2 className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* 健康状态 */}
        <div className="flex items-center gap-2">
          {selectedChannel.healthStatus === "Healthy" && (
            <Wifi className="h-4 w-4 text-emerald-400" />
          )}
          {selectedChannel.healthStatus === "Degraded" && (
            <Wifi className="h-4 w-4 text-amber-400" />
          )}
          {selectedChannel.healthStatus === "Cooldown" && (
            <Wifi className="h-4 w-4 text-orange-400" />
          )}
          {selectedChannel.healthStatus === "Unavailable" && (
            <Wifi className="h-4 w-4 text-red-400" />
          )}
          <span className="text-sm font-medium">
            {tHealth(selectedChannel.healthStatus, t)}
          </span>
          {selectedChannel.consecutiveFailures > 0 && (
            <span className="text-xs text-red-400">
              ({selectedChannel.consecutiveFailures} {t("channels.failures")})
            </span>
          )}
        </div>

        {/* 连接详情 */}
        <div>
          <p className="mb-1 text-xs font-medium text-slate-400">
            {t("channels.connection")}
          </p>
          <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3 space-y-2">
            <DetailItem label={t("channels.baseUrl")}>
              <span className="font-mono text-xs text-slate-300 break-all">
                {selectedChannel.baseUrl || t("channels.none")}
              </span>
            </DetailItem>
            <DetailItem label={t("channels.protocolLabel")}>
              <span className="flex items-center gap-1 flex-wrap justify-end">
                {(() => {
                  try {
                    const protocols: { protocol: string; path: string }[] =
                      JSON.parse(selectedChannel.protocols || "[]");
                    return protocols.map((p, i) => (
                      <span
                        key={i}
                        className="inline-flex items-center rounded bg-slate-800 px-1.5 py-0.5 text-[10px] font-mono text-slate-300"
                      >
                        {tProtocol(p.protocol, t)}
                        {p.path && (
                          <span className="ml-1 text-slate-500">{p.path}</span>
                        )}
                      </span>
                    ));
                  } catch {
                    return tProtocol(selectedChannel.protocol, t);
                  }
                })()}
              </span>
            </DetailItem>
            <DetailItem label={t("channels.billingLabel")}>
              {tBilling(selectedChannel.billingType, t)}
            </DetailItem>
            <DetailItem label={t("channels.priority")}>
              {selectedChannel.priority}
            </DetailItem>
          </div>
        </div>

        {/* 关联模型 */}
        {channelBoundModels.length > 0 && (
          <div>
            <p className="mb-1 text-xs font-medium text-slate-400">
              {t("channels.models")} ({channelBoundModels.length})
            </p>
            <div className="rounded-lg border border-slate-800 bg-slate-900/80 divide-y divide-slate-800/50">
              {channelBoundModels.map((cm) => {
                const m = models.find((mod) => mod.id === cm.modelId);
                return (
                  <div
                    key={cm.modelId}
                    className="px-3 py-2 flex items-center justify-between"
                  >
                    <div>
                      <p className="text-sm font-medium text-slate-200">
                        {m?.clientName ?? t("channels.unknown")}
                      </p>
                      <p className="text-xs text-slate-500">
                        {cm.currency === "CNY" ? "¥" : "$"}
                        {Number(cm.priceInput).toFixed(2)}/M in &middot;{" "}
                        {cm.currency === "CNY" ? "¥" : "$"}
                        {Number(cm.priceOutput).toFixed(2)}/M out
                      </p>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        )}

        {/* 配额信息 */}
        <div>
          <p className="mb-1 text-xs font-medium text-slate-400">
            {t("channels.quota")}
          </p>
          <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3 space-y-2">
            <DetailItem label={t("channels.monthlyQuota")}>
              {selectedChannel.monthlyQuota
                ? selectedChannel.monthlyQuota.toLocaleString()
                : t("channels.unlimited")}
            </DetailItem>
            <DetailItem label={t("channels.quotaPolicy")}>
              {tQuotaPolicy(selectedChannel.quotaPolicy, t)}
            </DetailItem>
          </div>
        </div>

        {/* 状态与元数据 */}
        <div>
          <p className="mb-1 text-xs font-medium text-slate-400">
            {t("channels.statusLabel")}
          </p>
          <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3 space-y-2">
            <DetailItem label={t("channels.enabled")}>
              {selectedChannel.enabled ? t("channels.yes") : t("channels.no")}
            </DetailItem>
            <DetailItem label={t("channels.apiKeyRef")}>
              <span className="font-mono text-xs text-slate-500">
                {selectedChannel.apiKeyRef || t("channels.none")}
              </span>
            </DetailItem>
            {selectedChannel.cooldownUntil && (
              <DetailItem label={t("channels.cooldownUntil")}>
                <span className="flex items-center gap-1 text-xs text-amber-400">
                  <Clock className="h-3 w-3" />
                  {new Date(selectedChannel.cooldownUntil).toLocaleString()}
                </span>
              </DetailItem>
            )}
            <DetailItem label={t("channels.created")}>
              <span className="text-xs text-slate-500">
                {new Date(selectedChannel.createdAt).toLocaleDateString()}
              </span>
            </DetailItem>
          </div>
        </div>

        {/* 操作按钮 */}
        <div className="flex items-center gap-2 pt-2 border-t border-slate-800">
          <button
            onClick={() => handleTestChannel(selectedChannel.id)}
            disabled={testingChannel === selectedChannel.id}
            className="inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs text-slate-400 transition-colors hover:bg-slate-800 hover:text-emerald-400 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {testingChannel === selectedChannel.id ? (
              <>
                <RefreshCw className="h-3.5 w-3.5 animate-spin" /> 测试中...
              </>
            ) : (
              <>
                <FlaskConical className="h-3.5 w-3.5" />{" "}
                {t("channels.testConnection")}
              </>
            )}
          </button>
          <button
            onClick={() => {
              void navigator.clipboard?.writeText(selectedChannel.baseUrl);
            }}
            className="inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs text-slate-400 transition-colors hover:bg-slate-800 hover:text-brand-400"
          >
            <Copy className="h-3.5 w-3.5" />
            {t("channels.copyUrl")}
          </button>
        </div>

        {/* 测试结果内联卡片 */}
        {testResults[selectedChannel.id] &&
          (() => {
            const r = testResults[selectedChannel.id];
            return (
              <div
                className={`mt-3 rounded-lg border p-3 space-y-1.5 ${
                  r.success
                    ? "border-emerald-500/30 bg-emerald-950/20"
                    : "border-red-500/30 bg-red-950/20"
                }`}
              >
                <div className="flex items-center justify-between">
                  <span className="flex items-center gap-1.5 text-sm font-medium">
                    {r.success ? (
                      <span className="text-emerald-400">✅ 连接成功</span>
                    ) : (
                      <span className="text-red-400">❌ 连接失败</span>
                    )}
                  </span>
                  {r.latencyMs > 0 && (
                    <span className="text-xs text-slate-400">
                      {r.latencyMs}ms
                    </span>
                  )}
                </div>
                <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
                  <div className="flex justify-between">
                    <span className="text-slate-500">状态</span>
                    <span className="text-slate-300">{r.message}</span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-slate-500">延迟</span>
                    <span className="text-slate-300">{r.latencyMs}ms</span>
                  </div>
                  <div className="flex justify-between col-span-2">
                    <span className="text-slate-500">测试时间</span>
                    <span className="text-slate-300">
                      {r.timestamp.toLocaleString()}
                    </span>
                  </div>
                </div>
              </div>
            );
          })()}
      </div>
    );
  }

  /** 详情面板中的紧凑键值对行 */
  function DetailItem({
    label,
    children,
  }: {
    label: string;
    children: React.ReactNode;
  }): React.JSX.Element {
    return (
      <div className="flex items-start justify-between gap-4">
        <span className="text-xs text-slate-500 shrink-0">{label}</span>
        <span className="text-xs text-slate-200 text-right">{children}</span>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-end gap-2">
        <button
          onClick={() => fetchData(false)}
          className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-400 transition-colors hover:text-slate-200"
        >
          <RefreshCw className="h-4 w-4" />
        </button>
      </div>

      {/* 标签栏 */}
      <div className="flex gap-1 border-b border-slate-800">
        {(["channels", "models"] as Tab[]).map((tab) => {
          const count = tab === "models" ? models.length : channels.length;
          return (
            <button
              key={tab}
              onClick={() => setActiveTab(tab)}
              className={`rounded-t px-4 py-2 text-sm font-medium transition-colors ${
                activeTab === tab
                  ? "border-b-2 border-brand-500 text-slate-100"
                  : "text-slate-500 hover:text-slate-300"
              }`}
            >
              {tab === "models" ? t("channels.models") : t("channels.channels")}
              <span className="ml-1.5 text-xs text-slate-600">({count})</span>
            </button>
          );
        })}
      </div>

      {loading ? (
        <div className="flex items-center justify-center py-16">
          <Spinner />
        </div>
      ) : activeTab === "models" ? (
        /* ═══════════ 模型标签页（提供商侧边栏 + 模型列表 + 详情） ═══════════ */
        <div className="grid gap-0 lg:grid-cols-[220px_1fr]">
          {/* 提供商侧边栏 */}
          <section className="space-y-3 border border-slate-800 rounded-xl bg-slate-900/60 overflow-hidden p-4">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("channels.providers")} ({providers.length})
            </h3>

            {/* "全部" 过滤器 */}
            <div
              onClick={() => setSelectedProvider(null)}
              className={`flex items-center justify-between rounded-lg border px-4 py-3 cursor-pointer transition-colors ${
                selectedProvider === null
                  ? "border-brand-500/50 bg-brand-600/10"
                  : "border-slate-800 bg-slate-900/50 hover:border-slate-700"
              }`}
            >
              <div>
                <p className="text-sm font-medium">{t("channels.all")}</p>
                <p className="text-xs text-slate-500">
                  {t("channels.models_count", { count: models.length })}
                </p>
              </div>
            </div>

            {providers.length === 0 ? (
              <EmptyState message={t("channels.noProviders")} />
            ) : (
              <div className="space-y-2">
                {providers.map((p) => (
                  <div
                    key={p.id}
                    onClick={() =>
                      setSelectedProvider(
                        selectedProvider === p.id ? null : p.id,
                      )
                    }
                    className={`group flex items-center justify-between rounded-lg border px-4 py-3 cursor-pointer transition-colors ${
                      selectedProvider === p.id
                        ? "border-brand-500/50 bg-brand-600/10"
                        : "border-slate-800 bg-slate-900/50 hover:border-slate-700"
                    }`}
                  >
                    <div>
                      <p className="text-sm font-medium">{p.name}</p>
                      <p className="text-xs text-slate-500">
                        {t("channels.models_count", {
                          count: models.filter((m) => m.providerId === p.id)
                            .length,
                        })}
                      </p>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          {/* 模型列表 + 详情面板 */}
          <div className="grid gap-0 lg:grid-cols-2">
            {/* 模型列表 */}
            <section className="border border-slate-800 rounded-xl bg-slate-900/60 overflow-hidden lg:rounded-r-none lg:ml-[-1px]">
              <div className="border-b border-slate-800 px-4 py-3">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
                      {selectedProvider
                        ? `${t("channels.models")} (${visibleModels.length})`
                        : `${t("channels.models")} (${models.length})`}
                    </h3>
                    {selectedProvider && (
                      <button
                        onClick={() => setSelectedProvider(null)}
                        className="text-xs text-slate-600 hover:text-slate-400"
                      >
                        {t("channels.clear")}
                      </button>
                    )}
                  </div>
                </div>
              </div>

              {visibleModels.length === 0 ? (
                <EmptyState message={t("channels.noModels")} />
              ) : (
                <div className="divide-y divide-slate-800/50 overflow-y-auto max-h-[60vh]">
                  {visibleModels.map((m) => (
                    <button
                      key={m.id}
                      onClick={() => {
                        const nextId = selectedModelId === m.id ? null : m.id;
                        setSelectedModelId(nextId);
                        if (nextId)
                          localStorage.setItem(LS_SELECTED_MODEL, nextId);
                        setSelectedChannelId(null);
                      }}
                      className={`w-full px-4 py-3 text-left transition-colors hover:bg-slate-800/40 ${
                        selectedModelId === m.id ? "bg-slate-800/60" : ""
                      }`}
                    >
                      <div className="flex items-center justify-between">
                        <p className="text-sm font-medium">{m.clientName}</p>
                        <ChevronRight className="h-3.5 w-3.5 text-slate-600" />
                      </div>
                      <div className="mt-1 flex items-center gap-2">
                        <Badge>
                          {formatContext(m.contextWindow)}{" "}
                          {t("channels.contextWindow")}
                        </Badge>
                      </div>
                      <p className="mt-1 text-xs text-slate-500">
                        {m.currency === "CNY" ? "¥" : "$"}
                        {Number(m.priceInput).toFixed(2)}/M in &middot;{" "}
                        {m.currency === "CNY" ? "¥" : "$"}
                        {Number(m.priceOutput).toFixed(2)}/M out
                      </p>
                      <p className="text-xs text-slate-600">
                        {t("channels.channels_count", {
                          count: m.channelCount,
                        })}
                      </p>
                    </button>
                  ))}
                </div>
              )}
            </section>

            {/* 模型详情面板 */}
            <section className="border border-slate-800 rounded-xl bg-slate-900/60 overflow-hidden lg:rounded-l-none lg:ml-[-1px]">
              <div className="border-b border-slate-800 px-4 py-3">
                <p className="text-xs font-medium text-slate-400">
                  {selectedModelId
                    ? (selectedModel?.clientName ?? t("channels.modelDetail"))
                    : t("channels.modelDetail")}
                </p>
              </div>
              <div className="overflow-y-auto max-h-[60vh]">
                {!selectedModel ? (
                  <div className="flex flex-col items-center justify-center py-16 text-slate-500">
                    <Shield className="mb-3 h-8 w-8" />
                    <p className="text-sm">
                      {t("channels.selectModelForDetail") ??
                        "Select a model to view details"}
                    </p>
                  </div>
                ) : selectedChannel && focusModelBinding ? (
                  renderBindingDetail()
                ) : (
                  renderModelDetail()
                )}
              </div>
            </section>
          </div>
        </div>
      ) : (
        /* ═══════════ 渠道标签页（列表 + 详情） ═══════════ */
        <div className="grid gap-0 lg:grid-cols-5">
          {/* 渠道列表 */}
          <section className="lg:col-span-2 border border-slate-800 rounded-xl bg-slate-900/60 overflow-hidden">
            <div className="border-b border-slate-800 px-4 py-3">
              <div className="flex items-center justify-between">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
                  {t("channels.channels")} ({channels.length})
                </h3>
              </div>
            </div>

            {channels.length === 0 ? (
              <EmptyState message={t("channels.noChannels")} />
            ) : (
              <div className="divide-y divide-slate-800/50 overflow-y-auto max-h-[60vh]">
                {channels
                  .sort((a, b) => {
                    const o: Record<string, number> = {
                      Healthy: 0,
                      Degraded: 1,
                      Cooldown: 2,
                      Unavailable: 3,
                    };
                    return (
                      (o[a.healthStatus] ?? 0) - (o[b.healthStatus] ?? 0) ||
                      a.priority - b.priority
                    );
                  })
                  .map((c) => (
                    <button
                      key={c.id}
                      onClick={() => {
                        const nextId = selectedChannelId === c.id ? null : c.id;
                        setSelectedChannelId(nextId);
                        if (nextId)
                          localStorage.setItem(LS_SELECTED_CHANNEL, nextId);
                        setFocusModelId(null);
                        setEditingChannel(false);
                      }}
                      className={`w-full px-4 py-3 text-left transition-colors hover:bg-slate-800/40 ${
                        selectedChannelId === c.id ? "bg-slate-800/60" : ""
                      }`}
                    >
                      <div className="flex items-center justify-between">
                        <p className="text-sm font-medium">{c.name}</p>
                        <div className="flex items-center gap-2">
                          {c.healthStatus === "Healthy" && (
                            <Wifi className="h-3.5 w-3.5 text-emerald-400" />
                          )}
                          {c.healthStatus === "Degraded" && (
                            <Wifi className="h-3.5 w-3.5 text-amber-400" />
                          )}
                          {c.healthStatus === "Cooldown" && (
                            <Wifi className="h-3.5 w-3.5 text-orange-400" />
                          )}
                          {c.healthStatus === "Unavailable" && (
                            <Wifi className="h-3.5 w-3.5 text-red-400" />
                          )}
                          <ChevronRight className="h-3.5 w-3.5 text-slate-600" />
                        </div>
                      </div>
                      <p className="mt-1 text-xs text-slate-500">
                        {tProtocol(c.protocol, t)} &middot;{" "}
                        {tBilling(c.billingType, t)} &middot; P{c.priority}
                      </p>
                      <p className="text-xs text-slate-600 truncate">
                        {c.baseUrl}
                      </p>
                    </button>
                  ))}
              </div>
            )}
          </section>

          {/* 渠道详情面板 */}
          <section className="lg:col-span-3 border border-slate-800 rounded-xl bg-slate-900/60 overflow-hidden lg:ml-[-1px] lg:rounded-l-none">
            <div className="border-b border-slate-800 px-4 py-3">
              <p className="text-xs font-medium text-slate-400">
                {t("channels.channelDetail") ?? "Channel Detail"}
              </p>
            </div>
            <div className="overflow-y-auto max-h-[60vh]">
              {!selectedChannel ? (
                <div className="flex flex-col items-center justify-center py-16 text-slate-500">
                  <Shield className="mb-3 h-8 w-8" />
                  <p className="text-sm">
                    {t("channels.selectChannelForDetail") ??
                      "Select a channel to view details"}
                  </p>
                </div>
              ) : (
                renderChannelDetail()
              )}
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
