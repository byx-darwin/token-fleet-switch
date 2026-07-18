import { useTranslation } from "react-i18next";
import { useCallback, useEffect, useMemo, useState } from "react";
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
  Plus,
  Trash2,
} from "lucide-react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import {
  Card,
  CardContent,
} from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Label } from "@/components/ui/label";
import { Checkbox } from "@/components/ui/checkbox";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@/components/ui/tabs";
import { Spinner } from "@/components/Spinner";
import { EmptyState } from "@/components/EmptyState";
import { ConfirmDeleteDialog } from "@/components/ConfirmDeleteDialog";
import ModelPicker from "@/components/model-picker";
import { toast } from "sonner";
import {
  useProviders,
  useCreateProvider,
  useUpdateProvider,
  useDeleteProvider,
} from "@/hooks/useProviders";
import {
  useModels,
  useCreateModel,
  useUpdateModel,
  useDeleteModel,
} from "@/hooks/useModels";
import {
  useChannels,
  useUpdateChannel,
  useChannelBindings,
  useCreateChannelBinding,
  useUpdateChannelBinding,
  useDeleteChannelBinding,
  useTestChannelConnection,
  useCreateChannel,
  useDeleteChannel,
} from "@/hooks/useChannels";
import { queryKeys } from "@/hooks/queryKeys";
import {
  listChannelModels,
} from "../invoke";
import type {
  Provider,
  Model,
  Protocol,
  QuotaPolicy,
  BillingType,
} from "../invoke";

type Tab = "models" | "channels";

const LS_SELECTED_CHANNEL = "tf_selectedChannelId";
const LS_SELECTED_MODEL = "tf_selectedModelId";

/** Format Unix timestamp (seconds or ms) to locale date string. */
function formatTimestamp(ts: string | number): string {
  const n = Number(ts);
  if (Number.isNaN(n)) return String(ts);
  // If the value is less than 1e12, treat as seconds
  const ms = n < 1e12 ? n * 1000 : n;
  return new Date(ms).toLocaleDateString();
}

/** Extract the first baseUrl from a protocols JSON string. */
function extractBaseUrl(protocolsJson: string, fallback?: string): string {
  try {
    const prots: { protocol: string; baseUrl?: string; path?: string }[] =
      JSON.parse(protocolsJson ?? "[]");
    return prots[0]?.baseUrl ?? fallback ?? "";
  } catch {
    return fallback ?? "";
  }
}

// ── Helper functions ───────────────────────────────────────────────────────────

/** Format token count into K/M suffix. */
function formatContext(n: unknown): string {
  const v = Number(n ?? 0);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}K`;
  return v.toString();
}

function tHealth(s: string, t: (k: string) => string): string {
  const map: Record<string, string> = {
    Healthy: t("channels.healthHealthy"),
    Degraded: t("channels.healthDegraded"),
    Cooldown: t("channels.healthCooldown"),
    Unavailable: t("channels.healthUnavailable"),
  };
  return map[s] ?? s;
}

function tProtocol(s: string, t: (k: string) => string): string {
  const map: Record<string, string> = {
    AnthropicMessages: t("channels.protoAnthropicMessages"),
    anthropic_messages: t("channels.protoAnthropicMessages"),
    OpenaiChat: t("channels.protoOpenaiChat"),
    openai_chat: t("channels.protoOpenaiChat"),
    OpenaiResponses: t("channels.protoOpenaiResponses"),
    openai_responses: t("channels.protoOpenaiResponses"),
  };
  return map[s] ?? s;
}

function tBilling(s: string, t: (k: string) => string): string {
  const map: Record<string, string> = {
    Metered: t("channels.billingMetered"),
    metered: t("channels.billingMetered"),
    FlatFee: t("channels.billingFlatFee"),
    flatfee: t("channels.billingFlatFee"),
  };
  return map[s] ?? s;
}

function tQuotaPolicy(s: string, t: (k: string) => string): string {
  const map: Record<string, string> = {
    FallbackToMetered: t("channels.quotaFallbackToMetered"),
    fallback: t("channels.quotaFallbackToMetered"),
    Block: t("channels.quotaBlock"),
    block: t("channels.quotaBlock"),
  };
  return map[s] ?? s;
}

/** Resolve the display fields for a channel-bound model row.
 *
 * When `models` cannot resolve the binding's `modelId`, the row falls back to
 * the binding's `upstreamName`/`currency`/`price*` — the authoritative data in
 * the join table — so the UI never shows a bare "unknown" label while richer
 * data is available.
 *
 * `unknownLabel` is injected (rather than read from `t`) so the function is
 * pure and unit-testable without an i18next mock.
 */
export function resolveBindingDisplay(
  cm: {
    modelId: string;
    upstreamName: string;
    priceInput: number;
    priceOutput: number;
    currency: string;
  },
  models: Model[],
  unknownLabel: string,
): {
  displayName: string;
  displayCurrency: string;
  displayInput: string;
  displayOutput: string;
} {
  const m = models.find((mod) => mod.id === cm.modelId);
  const displayName = m?.clientName || cm.upstreamName || unknownLabel;
  const displayCurrency = m?.currency || cm.currency;
  const displayInput = (m ? m.priceInput : cm.priceInput).toFixed(2);
  const displayOutput = (m ? m.priceOutput : cm.priceOutput).toFixed(2);
  return { displayName, displayCurrency, displayInput, displayOutput };
}

/** Map health status to Badge variant. */
function healthBadgeVariant(
  status: string,
): "default" | "secondary" | "destructive" | "outline" {
  switch (status) {
    case "Healthy":
      return "default";
    case "Degraded":
      return "secondary";
    case "Cooldown":
      return "outline";
    case "Unavailable":
      return "destructive";
    default:
      return "outline";
  }
}

// ── Page Component ─────────────────────────────────────────────────────────────

/** Compact key-value row for detail panels. */
function DetailItem({
  label,
  children,
}: {
  label: string;
  children: React.ReactNode;
}): React.JSX.Element {
  return (
    <div className="flex items-start justify-between gap-4">
      <span className="text-xs text-muted-foreground shrink-0">{label}</span>
      <span className="text-xs text-foreground text-right">{children}</span>
    </div>
  );
}

/** Inline form field wrapper. */
function Field({
  label,
  children,
}: {
  label: string;
  children: React.ReactNode;
}): React.JSX.Element {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-xs font-medium text-muted-foreground">
        {label}
      </span>
      {children}
    </label>
  );
}

export default function ChannelPage(): React.JSX.Element {
  const { t } = useTranslation();
  const queryClient = useQueryClient();

  // ── Queries ──
  const { data: providers = [], isLoading: providersLoading } = useProviders();
  const { data: channels = [], isLoading: channelsLoading, refetch: refetchChannels } = useChannels();

  const [selectedProviderId, setSelectedProviderId] = useState<string | null>(
    null,
  );
  const { data: models = [] } = useModels(selectedProviderId ?? undefined);

  const [selectedChannelId, setSelectedChannelId] = useState<string | null>(
    null,
  );
  const { data: bindings = [] } = useChannelBindings(
    selectedChannelId ?? "",
  );

  // All channel-model bindings (for model-to-channel lookup)
  const { data: allBindings = [] } = useQuery({
    queryKey: queryKeys.channels.allBindings,
    queryFn: () =>
      listChannelModels().then((v) => (Array.isArray(v) ? v : [])),
  });

  const isLoading = providersLoading || channelsLoading;

  // ── Mutations ──
  const createProvider = useCreateProvider();
  const updateProvider = useUpdateProvider();
  const deleteProvider = useDeleteProvider();

  const createModel = useCreateModel();
  const updateModel = useUpdateModel();
  const deleteModelMutation = useDeleteModel();

  const updateChannel = useUpdateChannel();
  const createBinding = useCreateChannelBinding();
  const updateBinding = useUpdateChannelBinding();
  const deleteBinding = useDeleteChannelBinding();
  const testConnection = useTestChannelConnection();

  // ── Local State ──

  // Tab
  const [activeTab, setActiveTab] = useState<Tab>("channels");

  // Model / Channel selection
  const [selectedModelId, setSelectedModelId] = useState<string | null>(null);
  const [focusModelId, setFocusModelId] = useState<string | null>(null);

  // Test connection
  const [testResults, setTestResults] = useState<
    Record<
      string,
      { success: boolean; latencyMs: number; message: string; timestamp: Date }
    >
  >({});

  // Channel editing
  const [editingChannel, setEditingChannel] = useState(false);
  const [channelEditForm, setChannelEditForm] = useState({
    name: "",
    priority: "",
    enabled: true,
    monthlyQuota: "",
    quotaPolicy: "FallbackToMetered" as QuotaPolicy,
    apiKeyRef: "",
    baseUrl: "",
    billingType: "Metered" as BillingType,
    selectedProtocols: [] as string[],
  });

  // Binding editing (from model tab -> channel detail)
  const [editingBinding, setEditingBinding] = useState(false);
  const [bindingEditForm, setBindingEditForm] = useState({
    priceInput: "",
    priceOutput: "",
    currency: "",
    selectedProtocols: [] as string[],
    path: "",
    upstreamName: "",
  });

  // Bind form (create new binding from model detail)
  const [showBindForm, setShowBindForm] = useState(false);
  const [deletingChannelId, setDeletingChannelId] = useState<string | null>(null);
  const [deletingBindingId, setDeletingBindingId] = useState<string | null>(
    null,
  );
  const deleteChannelMutation = useDeleteChannel();

  // Binding edit/delete in channel detail
  const [channelBindingEditingId, setChannelBindingEditingId] = useState<string | null>(null);
  const [channelBindingEditForm, setChannelBindingEditForm] = useState({
    upstreamName: "",
    priceInput: "",
    priceOutput: "",
    currency: "USD",
    selectedProtocols: [] as string[],
    path: "/v1/chat/completions",
  });
  const [deletingChannelBindingId, setDeletingChannelBindingId] = useState<string | null>(null);

  const [bindForm, setBindForm] = useState({
    channelId: "",
    upstreamName: "",
    priceInput: "",
    priceOutput: "",
    currency: "CNY",
    protocol: "OpenaiChat" as Protocol,
    path: "",
  });

  // ── Inline Binding Form State ──
  const [showInlineBindForm, setShowInlineBindForm] = useState(false);
  const [inlineBindForm, setInlineBindForm] = useState({
    modelId: "",
    upstreamName: "",
    pricingType: "per_token" as "per_token" | "tiered",
    // PerToken fields
    priceInput: "",
    priceOutput: "",
    cacheWritePrice: "",
    cacheReadPrice: "",
    // Tiered fields
    tiers: [] as Array<{
      upTo: string;
      priceInput: string;
      priceOutput: string;
      cacheWritePrice: string;
      cacheReadPrice: string;
    }>,
    // Common fields
    currency: "USD" as "USD" | "CNY",
    selectedProtocols: [] as string[],
  });

  // ── Provider CRUD state ──
  const [providerDialogOpen, setProviderDialogOpen] = useState(false);
  const [editingProvider, setEditingProvider] = useState<Provider | null>(null);
  const [providerName, setProviderName] = useState("");
  const [deletingProvider, setDeletingProvider] = useState<Provider | null>(
    null,
  );

  // ── Model CRUD state ──
  const [modelDialogOpen, setModelDialogOpen] = useState(false);
  const [modelForm, setModelForm] = useState({
    providerId: "",
    clientName: "",
    priceInput: "",
    priceOutput: "",
    currency: "CNY",
    contextWindow: "",
  });
  const [editingModel, setEditingModel] = useState(false);
  const [modelEditForm, setModelEditForm] = useState({
    clientName: "",
    priceInput: "",
    priceOutput: "",
    currency: "CNY",
    contextWindow: "",
  });
  const [deletingModelId, setDeletingModelId] = useState<string | null>(null);

  // ── Create channel dialog ──
  const [createChannelDialogOpen, setCreateChannelDialogOpen] = useState(false);
  const [newChannelForm, setNewChannelForm] = useState({
    name: "",
    baseUrl: "",
    apiKey: "",
    selectedProtocols: ["anthropic_messages"] as string[],
    billingType: "Metered" as BillingType,
    priority: "1",
    monthlyQuota: "",
    quotaPolicy: "FallbackToMetered" as QuotaPolicy,
  });

  const createChannelMutation = useCreateChannel();

  // ── Derived data ──
  const visibleModels = selectedProviderId
    ? models.filter((m) => m.providerId === selectedProviderId)
    : models;

  const selectedModel = models.find((m) => m.id === selectedModelId) ?? null;

  const modelChannels = selectedModelId
    ? channels.filter((c) =>
        allBindings.some(
          (cm) => cm.channelId === c.id && cm.modelId === selectedModelId,
        ),
      )
    : [];

  const selectedChannel =
    channels.find((c) => c.id === selectedChannelId) ?? null;

  const channelBoundModels = selectedChannel
    ? bindings.filter((cm) => cm.channelId === selectedChannel.id)
    : [];

  // ── Computed: Available models for binding ──
  const availableModels = useMemo(() => {
    const boundModelIds = new Set(channelBoundModels.map((cm) => cm.modelId));
    return models.filter((m) => !boundModelIds.has(m.id));
  }, [models, channelBoundModels]);

  const hasAvailableModels = availableModels.length > 0;

  // Available model IDs for the ModelPicker filter
  const availableModelIds = useMemo(
    () => availableModels.map((m) => m.id),
    [availableModels],
  );

  const focusModelBinding = focusModelId
    ? (bindings.find(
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

  // ── Effects: restore selection from localStorage ──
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

  // ── Handlers ──

  const handleTestChannel = useCallback(
    async (id: string) => {
      try {
        const result = await testConnection.mutateAsync(id);
        setTestResults((prev) => ({
          ...prev,
          [id]: {
            success: result.success,
            latencyMs: result.latencyMs,
            message: result.message,
            timestamp: new Date(),
          },
        }));
        if (result.success) {
          toast.success(`${t("channels.connectionSuccess")} — ${result.message}`);
        } else {
          toast.error(`${t("channels.connectionFailed")} — ${result.message}`);
        }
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
        toast.error(`${t("channels.connectionFailed")} — ${msg}`);
      }
      // 5秒后自动清除测试结果
      setTimeout(() => {
        setTestResults((prev) => {
          const next = { ...prev };
          delete next[id];
          return next;
        });
      }, 5000);
    },
    [testConnection],
  );

  const handleStartEditChannel = useCallback(() => {
    if (!selectedChannel) return;
    // Parse protocols JSON into array
    let parsedProtocols: string[] = [];
    try {
      const prots = JSON.parse(selectedChannel.protocols || "[]") as {
        protocol: string;
      }[];
      parsedProtocols = prots.map((p) => p.protocol);
    } catch {
      /* use empty */
    }
    setChannelEditForm({
      name: selectedChannel.name,
      priority: String(selectedChannel.priority),
      enabled: selectedChannel.enabled,
      monthlyQuota: selectedChannel.monthlyQuota
        ? String(selectedChannel.monthlyQuota)
        : "",
      quotaPolicy: selectedChannel.quotaPolicy,
      apiKeyRef: selectedChannel.apiKeyRef,
      baseUrl: extractBaseUrl(selectedChannel.protocols, selectedChannel.baseUrl),
      billingType: selectedChannel.billingType,
      selectedProtocols: parsedProtocols,
    });
    setEditingChannel(true);
  }, [selectedChannel]);

  const handleSaveChannel = useCallback(async () => {
    if (!selectedChannel) return;
    if (channelEditForm.selectedProtocols.length === 0) {
      toast.error(t("channels.saveFailed") ?? "At least one protocol is required");
      return;
    }
    const priority =
      parseInt(channelEditForm.priority, 10) || selectedChannel.priority;
    const monthlyQuota = channelEditForm.monthlyQuota
      ? parseInt(channelEditForm.monthlyQuota, 10)
      : undefined;
    try {
      // Build protocols JSON from selected protocols (using baseUrl from form)
      const protocolsJson = JSON.stringify(
        channelEditForm.selectedProtocols.map((p) => ({
          protocol: p,
          baseUrl: channelEditForm.baseUrl || extractBaseUrl(selectedChannel?.protocols || "", selectedChannel?.baseUrl),
        })),
      );
      await updateChannel.mutateAsync({
        id: selectedChannel.id,
        name: channelEditForm.name.trim() || selectedChannel.name,
        enabled: channelEditForm.enabled,
        priority,
        ...(monthlyQuota !== undefined && { monthlyQuota }),
        quotaPolicy: channelEditForm.quotaPolicy,
        apiKeyRef: channelEditForm.apiKeyRef,
        baseUrl: channelEditForm.baseUrl?.trim() || undefined,
        billingType: channelEditForm.billingType,
        protocols: protocolsJson,
      });
      setEditingChannel(false);
      toast.success(t("channels.channelUpdated") ?? "Channel updated");
    } catch (e) {
      toast.error(`${t("channels.saveFailed") ?? "Save failed"}: ${String(e)}`);
    }
  }, [selectedChannel, channelEditForm, updateChannel, t]);

  const handleDeleteChannel = useCallback(async () => {
    if (!selectedChannel) return;
    try {
      await deleteChannelMutation.mutateAsync(selectedChannel.id);
      setSelectedChannelId(null);
      localStorage.removeItem(LS_SELECTED_CHANNEL);
      setDeletingChannelId(null);
      toast.success(t("channels.channelDeleted") ?? "Channel deleted");
    } catch (e) {
      toast.error(`${t("channels.deleteFailed") ?? "Delete failed"}: ${String(e)}`);
    }
  }, [selectedChannel, deleteChannelMutation, t]);

  const handleSaveBinding = useCallback(async () => {
    if (!selectedChannel || !focusModelBinding) return;
    const pi = parseFloat(bindingEditForm.priceInput);
    const po = parseFloat(bindingEditForm.priceOutput);
    const protocolsToSave = bindingEditForm.selectedProtocols.length > 0
      ? bindingEditForm.selectedProtocols
      : [bindingEditForm.path ? "openai_chat" : "openai_chat"];
    const newProtocols = JSON.stringify(
      protocolsToSave.map((p) => ({ protocol: p, path: bindingEditForm.path || "/v1/chat/completions" })),
    );
    try {
      await updateBinding.mutateAsync({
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
      toast.success(t("channels.bindingUpdated") ?? "Binding updated");
    } catch (e) {
      toast.error(`${t("channels.saveFailed") ?? "Save failed"}: ${String(e)}`);
    }
  }, [
    selectedChannel,
    focusModelBinding,
    bindingEditForm,
    focusModel,
    updateBinding,
    t,
  ]);

  const handleBindChannel = useCallback(async () => {
    if (!selectedModel || !bindForm.channelId) return;
    const protocols = JSON.stringify([
      { protocol: bindForm.protocol, path: bindForm.path },
    ]);
    try {
      await createBinding.mutateAsync({
        channelId: bindForm.channelId,
        modelId: selectedModel.id,
        upstreamName: bindForm.upstreamName || selectedModel.clientName,
        priceInput: parseFloat(bindForm.priceInput) || 0,
        priceOutput: parseFloat(bindForm.priceOutput) || 0,
        currency: bindForm.currency,
        protocols,
      });
      setShowBindForm(false);
      toast.success(t("channels.bindingCreated") ?? "Binding created");
    } catch (e) {
      toast.error(`${t("channels.createFailed") ?? "Create failed"}: ${String(e)}`);
    }
  }, [selectedModel, bindForm, createBinding, t]);

  const handleStartEditChannelBinding = useCallback((cm: {
    modelId: string;
    upstreamName: string;
    priceInput: number;
    priceOutput: number;
    currency: string;
    protocols: string;
  }) => {
    setChannelBindingEditingId(cm.modelId);
    // Parse protocols to get current protocols and path
    let protocols: string[] = [];
    let path = "/v1/chat/completions";
    try {
      const prots = JSON.parse(cm.protocols || "[]") as { protocol: string; path: string }[];
      if (prots.length > 0) {
        protocols = prots.map((p) => p.protocol);
        path = prots[0].path || path;
      }
    } catch { /* use defaults */ }
    setChannelBindingEditForm({
      upstreamName: cm.upstreamName,
      priceInput: String(cm.priceInput),
      priceOutput: String(cm.priceOutput),
      currency: cm.currency,
      selectedProtocols: protocols,
      path,
    });
  }, []);

  const handleSaveChannelBinding = useCallback(async () => {
    if (!selectedChannel || !channelBindingEditingId) return;
    const pi = parseFloat(channelBindingEditForm.priceInput);
    const po = parseFloat(channelBindingEditForm.priceOutput);
    const newProtocols = JSON.stringify(
      channelBindingEditForm.selectedProtocols.map((p) => ({
        protocol: p,
        path: channelBindingEditForm.path,
      })),
    );
    try {
      await updateBinding.mutateAsync({
        channelId: selectedChannel.id,
        modelId: channelBindingEditingId,
        ...(pi && { priceInput: pi }),
        ...(po && { priceOutput: po }),
        currency: channelBindingEditForm.currency,
        protocols: newProtocols,
        upstreamName: channelBindingEditForm.upstreamName,
      });
      setChannelBindingEditingId(null);
      toast.success(t("channels.bindingUpdated") ?? "Binding updated");
    } catch (e) {
      toast.error(`${t("channels.saveFailed") ?? "Save failed"}: ${String(e)}`);
    }
  }, [selectedChannel, channelBindingEditingId, channelBindingEditForm, updateBinding, t]);

  const handleDeleteChannelBinding = useCallback(async () => {
    if (!selectedChannel || !deletingChannelBindingId) return;
    try {
      await deleteBinding.mutateAsync({
        channelId: selectedChannel.id,
        modelId: deletingChannelBindingId,
      });
      setDeletingChannelBindingId(null);
      toast.success(t("channels.bindingDeleted") ?? "Binding deleted");
    } catch (e) {
      toast.error(`${t("channels.deleteFailed") ?? "Delete failed"}: ${String(e)}`);
    }
  }, [selectedChannel, deletingChannelBindingId, deleteBinding, t]);

  // ── Inline Form Handlers ──
  const handleModelSelect = (modelId: string) => {
    const model = models.find((m) => m.id === modelId);
    if (!model) return;

    setInlineBindForm((f) => ({
      ...f,
      modelId,
      upstreamName: model.clientName,
      priceInput: String(model.priceInput),
      priceOutput: String(model.priceOutput),
      cacheWritePrice: "",
      cacheReadPrice: "",
      currency: model.currency as "USD" | "CNY",
      tiers: [{
        upTo: "",
        priceInput: String(model.priceInput),
        priceOutput: String(model.priceOutput),
        cacheWritePrice: "",
        cacheReadPrice: "",
      }],
    }));
  };

  const addTier = () => {
    setInlineBindForm((f) => ({
      ...f,
      tiers: [
        ...f.tiers,
        {
          upTo: "",
          priceInput: f.tiers[f.tiers.length - 1]?.priceInput || "",
          priceOutput: f.tiers[f.tiers.length - 1]?.priceOutput || "",
          cacheWritePrice: "",
          cacheReadPrice: "",
        },
      ],
    }));
  };

  const removeTier = (index: number) => {
    setInlineBindForm((f) => ({
      ...f,
      tiers: f.tiers.filter((_, i) => i !== index),
    }));
  };

  const resetInlineBindForm = () => {
    setInlineBindForm({
      modelId: "",
      upstreamName: "",
      pricingType: "per_token",
      priceInput: "",
      priceOutput: "",
      cacheWritePrice: "",
      cacheReadPrice: "",
      tiers: [{ upTo: "", priceInput: "", priceOutput: "", cacheWritePrice: "", cacheReadPrice: "" }],
      currency: "USD",
      selectedProtocols: [],
    });
  };

  const handleCreateInlineBinding = async () => {
    if (!selectedChannel || !inlineBindForm.modelId) return;

    // Build pricing JSON
    let pricingJson: string;
    if (inlineBindForm.pricingType === "per_token") {
      pricingJson = JSON.stringify({
        type: "per_token",
        input_per_mtok: parseFloat(inlineBindForm.priceInput) || 0,
        output_per_mtok: parseFloat(inlineBindForm.priceOutput) || 0,
        cache_write_per_mtok: inlineBindForm.cacheWritePrice
          ? parseFloat(inlineBindForm.cacheWritePrice)
          : undefined,
        cache_read_per_mtok: inlineBindForm.cacheReadPrice
          ? parseFloat(inlineBindForm.cacheReadPrice)
          : undefined,
        currency: inlineBindForm.currency,
      });
    } else {
      pricingJson = JSON.stringify({
        type: "tiered",
        dimension: { type: "tokens" },
        currency: inlineBindForm.currency,
        tiers: inlineBindForm.tiers.map((tier) => ({
          up_to: tier.upTo ? parseInt(tier.upTo, 10) : null,
          price: {
            type: "token",
            input_per_mtok: parseFloat(tier.priceInput) || 0,
            output_per_mtok: parseFloat(tier.priceOutput) || 0,
            cache_write_per_mtok: tier.cacheWritePrice
              ? parseFloat(tier.cacheWritePrice)
              : undefined,
            cache_read_per_mtok: tier.cacheReadPrice
              ? parseFloat(tier.cacheReadPrice)
              : undefined,
          },
        })),
      });
    }

    const channelProts: { protocol: string; path: string }[] = (() => {
      try {
        return JSON.parse(selectedChannel?.protocols || "[]");
      } catch {
        return [];
      }
    })();
    const selectedProts = inlineBindForm.selectedProtocols.length > 0
      ? inlineBindForm.selectedProtocols
      : channelProts.map((p) => p.protocol);
    const protocols = JSON.stringify(
      selectedProts.map((prot) => {
        const match = channelProts.find((p) => p.protocol === prot);
        return { protocol: prot, path: match?.path || "/v1/chat/completions" };
      }),
    );

    try {
      await createBinding.mutateAsync({
        channelId: selectedChannel.id,
        modelId: inlineBindForm.modelId,
        upstreamName: inlineBindForm.upstreamName,
        priceInput: parseFloat(inlineBindForm.priceInput) || 0,
        priceOutput: parseFloat(inlineBindForm.priceOutput) || 0,
        currency: inlineBindForm.currency,
        protocols,
        pricingJson,
      });

      toast.success(t("channels.bindingCreated"));
      setShowInlineBindForm(false);
      resetInlineBindForm();
    } catch (e) {
      toast.error(`${t("channels.createFailed")}: ${String(e)}`);
    }
  };

  // ── Create Channel handler ──
  const handleCreateChannel = useCallback(async () => {
    if (!newChannelForm.name.trim() || !newChannelForm.baseUrl.trim()) {
      toast.error(t("channels.createFailed") ?? "Name and Base URL are required");
      return;
    }
    if (newChannelForm.selectedProtocols.length === 0) {
      toast.error(t("channels.createFailed") ?? "At least one protocol is required");
      return;
    }
    try {
      // Build protocols JSON from selected protocols (using baseUrl from form)
      const protocolsJson = JSON.stringify(
        newChannelForm.selectedProtocols.map((p) => ({
          protocol: p,
          baseUrl: newChannelForm.baseUrl.trim(),
        })),
      );
      await createChannelMutation.mutateAsync({
        name: newChannelForm.name.trim(),
        baseUrl: newChannelForm.baseUrl.trim(),
        apiKey: newChannelForm.apiKey || undefined,
        protocol: newChannelForm.selectedProtocols[0] as Protocol,
        protocols: protocolsJson,
        billingType: newChannelForm.billingType,
        priority: parseInt(newChannelForm.priority, 10) || 1,
        monthlyQuota: newChannelForm.monthlyQuota
          ? parseInt(newChannelForm.monthlyQuota, 10)
          : undefined,
        quotaPolicy: newChannelForm.quotaPolicy,
      });
      setCreateChannelDialogOpen(false);
      setNewChannelForm({
        name: "",
        baseUrl: "",
        apiKey: "",
        selectedProtocols: ["anthropic_messages"],
        billingType: "Metered",
        priority: "1",
        monthlyQuota: "",
        quotaPolicy: "FallbackToMetered",
      });
      toast.success(t("channels.channelCreated") ?? "Channel created");
      // Force refetch after creation to ensure UI shows new channel
      setTimeout(() => { void refetchChannels(); }, 300);
    } catch (e) {
      toast.error(`${t("channels.createFailed") ?? "Create failed"}: ${String(e)}`);
    }
  }, [newChannelForm, createChannelMutation, refetchChannels, t]);

  // ── Provider CRUD handlers ──
  const handleOpenCreateProvider = useCallback(() => {
    setEditingProvider(null);
    setProviderName("");
    setProviderDialogOpen(true);
  }, []);

  const handleOpenEditProvider = useCallback((p: Provider) => {
    setEditingProvider(p);
    setProviderName(p.name);
    setProviderDialogOpen(true);
  }, []);

  const handleSaveProvider = useCallback(async () => {
    const name = providerName.trim();
    if (!name) return;
    try {
      if (editingProvider) {
        await updateProvider.mutateAsync({ id: editingProvider.id, name });
        toast.success(t("channels.providerUpdated") ?? "Provider updated");
      } else {
        await createProvider.mutateAsync(name);
        toast.success(t("channels.providerCreated") ?? "Provider created");
      }
      setProviderDialogOpen(false);
    } catch (e) {
      toast.error(`${t("channels.saveFailed") ?? "Save failed"}: ${String(e)}`);
    }
  }, [providerName, editingProvider, createProvider, updateProvider, t]);

  const handleDeleteProvider = useCallback(async () => {
    if (!deletingProvider) return;
    try {
      await deleteProvider.mutateAsync(deletingProvider.id);
      toast.success(t("channels.providerDeleted") ?? "Provider deleted");
      setDeletingProvider(null);
      if (selectedProviderId === deletingProvider.id) {
        setSelectedProviderId(null);
      }
    } catch (e) {
      toast.error(`${t("channels.deleteFailed") ?? "Delete failed"}: ${String(e)}`);
    }
  }, [deletingProvider, deleteProvider, t, selectedProviderId]);

  // ── Model CRUD handlers ──
  const handleOpenCreateModel = useCallback(() => {
    setModelForm({
      providerId: selectedProviderId ?? providers[0]?.id ?? "",
      clientName: "",
      priceInput: "",
      priceOutput: "",
      currency: "CNY",
      contextWindow: "",
    });
    setModelDialogOpen(true);
  }, [selectedProviderId, providers]);

  const handleSaveNewModel = useCallback(async () => {
    const priceInput = parseFloat(modelForm.priceInput);
    const priceOutput = parseFloat(modelForm.priceOutput);
    const contextWindow = parseInt(modelForm.contextWindow, 10);
    if (!modelForm.providerId || !modelForm.clientName.trim()) return;
    try {
      await createModel.mutateAsync({
        providerId: modelForm.providerId,
        clientName: modelForm.clientName.trim(),
        priceInput: isNaN(priceInput) ? 0 : priceInput,
        priceOutput: isNaN(priceOutput) ? 0 : priceOutput,
        contextWindow: isNaN(contextWindow) ? 0 : contextWindow,
      });
      setModelDialogOpen(false);
      toast.success(t("channels.modelCreated") ?? "Model created");
    } catch (e) {
      toast.error(`${t("channels.createFailed") ?? "Create failed"}: ${String(e)}`);
    }
  }, [modelForm, createModel, t]);

  const handleStartEditModel = useCallback(() => {
    if (!selectedModel) return;
    setModelEditForm({
      clientName: selectedModel.clientName,
      priceInput: String(selectedModel.priceInput),
      priceOutput: String(selectedModel.priceOutput),
      currency: selectedModel.currency,
      contextWindow: String(selectedModel.contextWindow),
    });
    setEditingModel(true);
  }, [selectedModel]);

  const handleSaveEditModel = useCallback(async () => {
    if (!selectedModel) return;
    const priceInput = parseFloat(modelEditForm.priceInput);
    const priceOutput = parseFloat(modelEditForm.priceOutput);
    const contextWindow = parseInt(modelEditForm.contextWindow, 10);
    try {
      await updateModel.mutateAsync({
        id: selectedModel.id,
        clientName: modelEditForm.clientName.trim() || undefined,
        priceInput: isNaN(priceInput) ? undefined : priceInput,
        priceOutput: isNaN(priceOutput) ? undefined : priceOutput,
        currency: modelEditForm.currency || undefined,
        contextWindow: isNaN(contextWindow) ? undefined : contextWindow,
      });
      setEditingModel(false);
      toast.success(t("channels.modelUpdated") ?? "Model updated");
    } catch (e) {
      toast.error(`${t("channels.saveFailed") ?? "Save failed"}: ${String(e)}`);
    }
  }, [selectedModel, modelEditForm, updateModel, t]);

  const handleDeleteModel = useCallback(async () => {
    if (!deletingModelId) return;
    try {
      await deleteModelMutation.mutateAsync(deletingModelId);
      toast.success(t("channels.modelDeleted") ?? "Model deleted");
      setDeletingModelId(null);
      if (selectedModelId === deletingModelId) {
        setSelectedModelId(null);
      }
    } catch (e) {
      toast.error(`${t("channels.deleteFailed") ?? "Delete failed"}: ${String(e)}`);
    }
  }, [deletingModelId, deleteModelMutation, t, selectedModelId]);

  // ── Render helpers ──

  // ── Render: Model Detail Panel ──

  function renderModelDetail(): React.JSX.Element | null {
    if (!selectedModel) return null;
    const provider = providers.find((p) => p.id === selectedModel.providerId);

    if (editingModel) {
      return (
        <div className="p-4 space-y-4">
          <div className="flex items-center justify-between">
            <h3 className="text-base font-semibold">
              {t("channels.editModel") ?? "Edit Model"}
            </h3>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setEditingModel(false)}
            >
              {t("common.cancel")}
            </Button>
          </div>
          <div className="space-y-3">
            <Field label={t("channels.formClientName")}>
              <Input
                value={modelEditForm.clientName}
                onChange={(e) =>
                  setModelEditForm((f) => ({ ...f, clientName: e.target.value }))
                }
              />
            </Field>
            <div className="grid grid-cols-2 gap-3">
              <Field label={t("channels.inputPrice") ?? "Input $/M"}>
                <Input
                  type="number"
                  step="any"
                  value={modelEditForm.priceInput}
                  onChange={(e) =>
                    setModelEditForm((f) => ({
                      ...f,
                      priceInput: e.target.value,
                    }))
                  }
                />
              </Field>
              <Field label={t("channels.outputPrice") ?? "Output $/M"}>
                <Input
                  type="number"
                  step="any"
                  value={modelEditForm.priceOutput}
                  onChange={(e) =>
                    setModelEditForm((f) => ({
                      ...f,
                      priceOutput: e.target.value,
                    }))
                  }
                />
              </Field>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <Field label={t("channels.currency") ?? "Currency"}>
                <Select
                  value={modelEditForm.currency}
                  onValueChange={(v) =>
                    setModelEditForm((f) => ({ ...f, currency: v }))
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="CNY">CNY</SelectItem>
                    <SelectItem value="USD">USD</SelectItem>
                  </SelectContent>
                </Select>
              </Field>
              <Field label={t("channels.contextWindow") ?? "Context"}>
                <Input
                  type="number"
                  value={modelEditForm.contextWindow}
                  onChange={(e) =>
                    setModelEditForm((f) => ({
                      ...f,
                      contextWindow: e.target.value,
                    }))
                  }
                />
              </Field>
            </div>
          </div>
          <div className="flex justify-end gap-2 pt-2 border-t border-border">
            <Button variant="outline" onClick={() => setEditingModel(false)}>
              {t("common.cancel")}
            </Button>
            <Button onClick={handleSaveEditModel} disabled={updateModel.isPending}>
              {updateModel.isPending ? (
                <Spinner className="h-4 w-4" />
              ) : (
                <Save className="h-3.5 w-3.5" />
              )}
              {t("common.save")}
            </Button>
          </div>
        </div>
      );
    }

    return (
      <div className="p-4 space-y-4">
        {/* Header with actions */}
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-base font-semibold">
              {selectedModel.clientName}
            </h3>
            <p className="text-xs text-muted-foreground">
              {provider?.name ?? "Unknown"} &middot;{" "}
              {t("channels.contextWindow")}: {formatContext(selectedModel.contextWindow)}
            </p>
          </div>
          <div className="flex items-center gap-1">
            <Button
              variant="ghost"
              size="icon-xs"
              onClick={handleStartEditModel}
              title={t("common.edit") ?? "Edit"}
            >
              <Edit2 className="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="ghost"
              size="icon-xs"
              onClick={() => setDeletingModelId(selectedModel.id)}
              title={t("common.delete") ?? "Delete"}
              className="text-destructive hover:text-destructive"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </Button>
          </div>
        </div>

        {/* Pricing / info */}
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

        {/* Bound channels */}
        <div>
          <div className="flex items-center justify-between mb-2">
            <p className="text-xs font-medium text-muted-foreground">
              {t("channels.modelChannels") ?? "Channels"} ({modelChannels.length})
            </p>
            <Button
              variant="ghost"
              size="icon-xs"
              onClick={() => {
                setShowBindForm(!showBindForm);
                if (!showBindForm) {
                  const ch = channels.find(
                    (c) =>
                      !allBindings.some(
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
            >
              <Plus className="h-4 w-4" />
            </Button>
          </div>

          {showBindForm && (
            <div className="mb-3 rounded-lg border border-primary/30 bg-primary/5 p-3 space-y-2">
              <Field label="Channel">
                <Select
                  value={bindForm.channelId}
                  onValueChange={(v) => {
                    const c = channels.find((ch) => ch.id === v);
                    setBindForm((f) => ({
                      ...f,
                      channelId: v,
                      protocol: c
                        ? (() => {
                            try {
                              const arr = JSON.parse(c.protocols || "[]") as {
                                protocol: string;
                                path: string;
                              }[];
                              return (arr[0]?.protocol as Protocol) ?? "OpenaiChat";
                            } catch {
                              return "OpenaiChat" as Protocol;
                            }
                          })()
                        : f.protocol,
                      path: c
                        ? (() => {
                            try {
                              const arr = JSON.parse(c.protocols || "[]") as {
                                protocol: string;
                                path: string;
                              }[];
                              return arr[0]?.path ?? "";
                            } catch {
                              return "";
                            }
                          })()
                        : f.path,
                    }));
                  }}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue placeholder="--" />
                  </SelectTrigger>
                  <SelectContent>
                    {channels
                      .filter(
                        (c) =>
                          !allBindings.some(
                            (cm) =>
                              cm.channelId === c.id &&
                              cm.modelId === selectedModel.id,
                          ),
                      )
                      .map((c) => (
                        <SelectItem key={c.id} value={c.id}>
                          {c.name}
                        </SelectItem>
                      ))}
                  </SelectContent>
                </Select>
              </Field>
              <Field label="Upstream">
                <Input
                  value={bindForm.upstreamName}
                  onChange={(e) =>
                    setBindForm((f) => ({ ...f, upstreamName: e.target.value }))
                  }
                />
              </Field>
              <div className="grid grid-cols-3 gap-2">
                <Field label="Input $/M">
                  <Input
                    type="number"
                    step="any"
                    value={bindForm.priceInput}
                    onChange={(e) =>
                      setBindForm((f) => ({ ...f, priceInput: e.target.value }))
                    }
                  />
                </Field>
                <Field label="Output $/M">
                  <Input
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
                  <Select
                    value={bindForm.currency}
                    onValueChange={(v) =>
                      setBindForm((f) => ({ ...f, currency: v }))
                    }
                  >
                    <SelectTrigger>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="CNY">CNY</SelectItem>
                      <SelectItem value="USD">USD</SelectItem>
                    </SelectContent>
                  </Select>
                </Field>
              </div>
              <div className="flex justify-end gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => setShowBindForm(false)}
                >
                  {t("common.cancel")}
                </Button>
                <Button
                  size="sm"
                  onClick={handleBindChannel}
                  disabled={!bindForm.channelId || createBinding.isPending}
                >
                  {createBinding.isPending ? (
                    <Spinner className="h-3.5 w-3.5" />
                  ) : null}
                  {t("common.create")}
                </Button>
              </div>
            </div>
          )}

          {modelChannels.length === 0 ? (
            <div className="rounded-lg border border-border bg-muted/30 px-4 py-6 text-center text-sm text-muted-foreground">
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
                    className={`w-full rounded-lg border px-3 py-2.5 text-left transition-colors hover:bg-accent/40 ${
                      selectedChannelId === ch.id
                        ? "border-primary/50 bg-primary/10"
                        : "border-border bg-muted/30"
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
                            <span className="text-[10px] text-destructive">
                              {t("common.delete")}?
                            </span>
                            <span
                              onClick={(e) => {
                                e.stopPropagation();
                                void deleteBinding
                                  .mutateAsync({
                                    channelId: ch.id,
                                    modelId: selectedModel!.id,
                                  })
                                  .then(() => setDeletingBindingId(null));
                              }}
                              className="cursor-pointer text-destructive text-xs font-bold"
                            >
                              &#10003;
                            </span>
                            <span
                              onClick={(e) => {
                                e.stopPropagation();
                                setDeletingBindingId(null);
                              }}
                              className="cursor-pointer text-muted-foreground text-xs"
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
                            className="cursor-pointer rounded p-0.5 text-muted-foreground hover:text-destructive text-xs leading-none"
                          >
                            &times;
                          </span>
                        )}
                        <ChevronRight className="h-3.5 w-3.5 text-muted-foreground" />
                      </div>
                    </div>
                    <div className="mt-0.5 flex items-center gap-2 text-xs text-muted-foreground">
                      <span>{tProtocol(ch.protocol, t)}</span>
                      <span>&middot;</span>
                      <span>P{ch.priority}</span>
                      <span>&middot;</span>
                      <span className="truncate">{extractBaseUrl(ch.protocols, ch.baseUrl)}</span>
                    </div>
                  </button>
                ))}
            </div>
          )}
        </div>
      </div>
    );
  }

  // ── Render: Binding Detail (model tab, channel selected) ──

  function renderBindingDetail(): React.JSX.Element | null {
    if (!selectedChannel || !focusModelBinding || !focusModel) return null;

    const protocols: { protocol: string; path: string }[] = (() => {
      try {
        return JSON.parse(focusModelBinding.protocols || "[]") as {
          protocol: string;
          path: string;
        }[];
      } catch {
        return [];
      }
    })();

    return (
      <div className="p-4 space-y-4">
        <div className="flex items-center justify-between">
          <p className="text-xs text-muted-foreground uppercase tracking-wider">
            {t("channels.bindingDetail") ?? "Channel-Model Binding"}
          </p>
          <Button
            variant="ghost"
            size="icon-xs"
            onClick={() => {
              const parsed = (() => {
                try {
                  const arr = JSON.parse(
                    focusModelBinding.protocols || "[]",
                  ) as { protocol: string; path: string }[];
                  return {
                    protocols: arr.map((x) => x.protocol),
                    path: arr[0]?.path ?? "/v1/chat/completions",
                  };
                } catch {
                  return {
                    protocols: ["openai_chat"] as string[],
                    path: "/v1/chat/completions",
                  };
                }
              })();
              setBindingEditForm({
                priceInput: String(focusModelBinding.priceInput),
                priceOutput: String(focusModelBinding.priceOutput),
                currency: focusModelBinding.currency,
                selectedProtocols: parsed.protocols,
                path: parsed.path,
                upstreamName:
                  focusModelBinding.upstreamName || focusModel.clientName,
              });
              setEditingBinding(!editingBinding);
            }}
          >
            {editingBinding ? (
              <Save className="h-3.5 w-3.5" />
            ) : (
              <Edit2 className="h-3.5 w-3.5" />
            )}
          </Button>
        </div>

        {editingBinding && (
          <div className="space-y-3 rounded-lg border border-primary/30 bg-primary/5 p-3">
            <Field label={t("channels.upstreamName")}>
              <Input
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
              <Input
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
              <Input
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
              <Select
                value={bindingEditForm.currency}
                onValueChange={(v) =>
                  setBindingEditForm((f) => ({ ...f, currency: v }))
                }
              >
                <SelectTrigger className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="USD">USD</SelectItem>
                  <SelectItem value="CNY">CNY</SelectItem>
                </SelectContent>
              </Select>
            </Field>
            <Field label={t("channels.protocolLabel")}>
              {(() => {
                const chProts: { protocol: string; path: string }[] = (() => {
                  try {
                    return JSON.parse(selectedChannel.protocols || "[]") as {
                      protocol: string;
                      path: string;
                    }[];
                  } catch {
                    return [];
                  }
                })();
                if (chProts.length === 0)
                  return <Input readOnly value="--" />;
                return (
                  <div className="space-y-1.5">
                    {chProts.map((p, i) => (
                      <label
                        key={i}
                        className="flex items-center gap-2 cursor-pointer text-sm"
                      >
                        <Checkbox
                          checked={bindingEditForm.selectedProtocols.includes(p.protocol)}
                          onCheckedChange={(checked) => {
                            setBindingEditForm((f) => ({
                              ...f,
                              selectedProtocols: checked
                                ? [...f.selectedProtocols, p.protocol]
                                : f.selectedProtocols.filter((v) => v !== p.protocol),
                            }));
                          }}
                        />
                        <span>{tProtocol(p.protocol, t)} ({p.path})</span>
                      </label>
                    ))}
                  </div>
                );
              })()}
            </Field>
            <div className="flex justify-end gap-2">
              <Button
                variant="outline"
                size="sm"
                onClick={() => setEditingBinding(false)}
              >
                {t("common.cancel")}
              </Button>
              <Button size="sm" onClick={handleSaveBinding} disabled={updateBinding.isPending}>
                <Save className="h-3.5 w-3.5" />
                {t("common.save")}
              </Button>
            </div>
          </div>
        )}

        {/* Model info */}
        <div>
          <h3 className="text-base font-semibold">{focusModel.clientName}</h3>
          {focusModelBinding.upstreamName && (
            <p className="text-xs text-muted-foreground mt-0.5">
              {t("channels.upstream")}: {focusModelBinding.upstreamName}
            </p>
          )}
        </div>

        {/* Channel link */}
        <div className="rounded-lg border border-border bg-muted/50 p-3">
          <div className="flex items-center justify-between">
            <span className="text-xs text-muted-foreground">
              {t("channels.channels")}
            </span>
            <span className="text-sm">{selectedChannel.name}</span>
          </div>
        </div>

        {/* Protocol info */}
        <div>
          <p className="mb-1 text-xs font-medium text-muted-foreground">
            {t("channels.connection")}
          </p>
          <div className="rounded-lg border border-border bg-muted/50 p-3 space-y-1">
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">
                {protocols[0] ? tProtocol(protocols[0].protocol, t) : "--"}
              </span>
              <span className="font-mono">
                {protocols[0]?.path ?? "--"}
              </span>
            </div>
            <div className="flex items-center justify-between text-xs pt-1 border-t border-border">
              <span className="text-muted-foreground">Base URL</span>
              <span className="font-mono truncate max-w-[200px]">
                {extractBaseUrl(selectedChannel.protocols, selectedChannel.baseUrl)}
              </span>
            </div>
          </div>
        </div>

        {/* Pricing info */}
        <div>
          <p className="mb-1 text-xs font-medium text-muted-foreground">
            {t("cost.costColumn") ?? "Pricing"}
          </p>
          <div className="rounded-lg border border-border bg-muted/50 p-3 space-y-2">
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

  // ── Render: Channel Detail Panel ──

  function renderChannelDetail(): React.JSX.Element | null {
    if (!selectedChannel) return null;

    if (editingChannel) {
      return (
        <div className="p-4 space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-base font-semibold">
                {t("channels.editChannel") ?? "Edit Channel"}
              </h3>
              <p className="text-xs text-muted-foreground">
                {selectedChannel.name}
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              onClick={() => setEditingChannel(false)}
            >
              {t("common.cancel")}
            </Button>
          </div>

          <div className="space-y-3">
            <Field label={t("channels.formName")}>
              <Input
                value={channelEditForm.name}
                onChange={(e) =>
                  setChannelEditForm((f) => ({ ...f, name: e.target.value }))
                }
              />
            </Field>
            <Field label={t("channels.apiKeyRef")}>
              <Input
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
            <Field label={t("channels.baseUrl") ?? "Base URL"}>
              <Input
                value={channelEditForm.baseUrl}
                onChange={(e) =>
                  setChannelEditForm((f) => ({ ...f, baseUrl: e.target.value }))
                }
                placeholder={t("channels.baseUrlPlaceholder") ?? "e.g. https://api.anthropic.com"}
              />
            </Field>
            <Field label={t("channels.billingLabel") ?? "Billing Type"}>
              <Select
                value={channelEditForm.billingType}
                onValueChange={(v) =>
                  setChannelEditForm((f) => ({ ...f, billingType: v as BillingType }))
                }
              >
                <SelectTrigger><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="Metered">{t("channels.billingMetered")}</SelectItem>
                  <SelectItem value="FlatFee">{t("channels.billingFlatFee")}</SelectItem>
                </SelectContent>
              </Select>
            </Field>
            <Field label={t("channels.protocolLabel") ?? "Protocols"}>
              <div className="space-y-1.5">
                {([
                  { value: "anthropic_messages", label: "Anthropic Messages" },
                  { value: "openai_chat", label: "OpenAI Chat" },
                  { value: "openai_responses", label: "OpenAI Responses" },
                ] as const).map((p) => (
                  <label
                    key={p.value}
                    className="flex items-center gap-2 cursor-pointer text-sm"
                  >
                    <Checkbox
                      checked={channelEditForm.selectedProtocols.includes(p.value)}
                      onCheckedChange={(checked) => {
                        setChannelEditForm((f) => ({
                          ...f,
                          selectedProtocols: checked
                            ? [...f.selectedProtocols, p.value]
                            : f.selectedProtocols.filter((v) => v !== p.value),
                        }));
                      }}
                    />
                    {p.label}
                  </label>
                ))}
              </div>
            </Field>
            <div className="grid grid-cols-2 gap-3">
              <Field label={t("channels.priority")}>
                <Input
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
                <Input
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
                <p className="text-[11px] text-muted-foreground">
                  {t("channels.monthlyQuotaHint") ?? "Token limit per month. Leave empty for no limit."}
                </p>
              </Field>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <Field label={t("channels.enabled")}>
                <Select
                  value={String(channelEditForm.enabled)}
                  onValueChange={(v) =>
                    setChannelEditForm((f) => ({
                      ...f,
                      enabled: v === "true",
                    }))
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="true">{t("channels.yes")}</SelectItem>
                    <SelectItem value="false">{t("channels.no")}</SelectItem>
                  </SelectContent>
                </Select>
              </Field>
              <Field label={t("channels.quotaPolicy")}>
                <Select
                  value={channelEditForm.quotaPolicy}
                  onValueChange={(v) =>
                    setChannelEditForm((f) => ({
                      ...f,
                      quotaPolicy: v as QuotaPolicy,
                    }))
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="FallbackToMetered">
                      {t("channels.quotaFallbackToMetered")}
                    </SelectItem>
                    <SelectItem value="Block">{t("channels.quotaBlock")}</SelectItem>
                  </SelectContent>
                </Select>
              </Field>
            </div>
          </div>

          {/* Read-only info */}
          <div className="rounded-lg border border-border bg-muted/30 p-3 space-y-2">
            <div className="text-xs">
              <span className="text-muted-foreground">
                {t("channels.baseUrl")}:{" "}
              </span>
              <span className="font-mono break-all">
                {extractBaseUrl(selectedChannel.protocols, selectedChannel.baseUrl) || t("channels.none")}
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2 text-xs">
              <div>
                <span className="text-muted-foreground">
                  {t("channels.protocolLabel")}:{" "}
                </span>
                <span>{tProtocol(selectedChannel.protocol, t)}</span>
              </div>
              <div>
                <span className="text-muted-foreground">
                  {t("channels.billingLabel")}:{" "}
                </span>
                <span>{tBilling(selectedChannel.billingType, t)}</span>
              </div>
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-2 border-t border-border">
            <Button
              variant="outline"
              size="sm"
              onClick={() => setEditingChannel(false)}
            >
              {t("common.cancel")}
            </Button>
            <Button
              size="sm"
              onClick={handleSaveChannel}
              disabled={updateChannel.isPending}
            >
              <Save className="h-3.5 w-3.5" />
              {t("common.save")}
            </Button>
          </div>
        </div>
      );
    }

    return (
      <div className="p-4 space-y-4">
        {/* Header */}
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-base font-semibold">{selectedChannel.name}</h3>
            <p className="text-xs text-muted-foreground">
              {channelProvider?.name ?? t("channels.unknown")} /{" "}
              {channelModel?.clientName ??
                channelBoundModels[0]?.upstreamName ??
                t("channels.unknown")}
            </p>
          </div>
          <div className="flex items-center gap-1">
            <Button variant="ghost" size="icon-xs" onClick={handleStartEditChannel}>
              <Edit2 className="h-3.5 w-3.5" />
            </Button>
            <Button
              variant="ghost"
              size="icon-xs"
              onClick={() => setDeletingChannelId(selectedChannel.id)}
              title={t("common.delete") ?? "Delete"}
              className="text-destructive hover:text-destructive"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </Button>
          </div>
        </div>

        {/* Health status */}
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
          <Badge variant={healthBadgeVariant(selectedChannel.healthStatus)}>
            {tHealth(selectedChannel.healthStatus, t)}
          </Badge>
          {selectedChannel.consecutiveFailures > 0 && (
            <span className="text-xs text-destructive">
              ({selectedChannel.consecutiveFailures} {t("channels.failures")})
            </span>
          )}
        </div>

        {/* Connection details */}
        <div>
          <p className="mb-1 text-xs font-medium text-muted-foreground">
            {t("channels.connection")}
          </p>
          <div className="rounded-lg border border-border bg-muted/50 p-3 space-y-2">
            <DetailItem label={t("channels.baseUrl")}>
              <span className="font-mono text-xs break-all">
                {extractBaseUrl(selectedChannel.protocols, selectedChannel.baseUrl) || t("channels.none")}
              </span>
            </DetailItem>
            <DetailItem label={t("channels.protocolLabel")}>
              <span className="flex items-center gap-1 flex-wrap justify-end">
                {(() => {
                  try {
                    const prots: { protocol: string; baseUrl?: string; path: string }[] =
                      JSON.parse(selectedChannel.protocols || "[]");
                    return prots.map((p, i) => (
                      <span
                        key={i}
                        className="inline-flex items-center rounded bg-muted px-1.5 py-0.5 text-[10px] font-mono"
                      >
                        {tProtocol(p.protocol, t)}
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

        {/* Bound models */}
        <div>
          <div className="flex items-center justify-between mb-1">
            <p className="text-xs font-medium text-muted-foreground">
              {t("channels.models")} ({channelBoundModels.length})
            </p>
            <Button
              variant="ghost"
              size="icon-xs"
              onClick={() => setShowInlineBindForm(!showInlineBindForm)}
              disabled={!hasAvailableModels}
              title={
                !hasAvailableModels
                  ? t("channels.noAvailableModels")
                  : showInlineBindForm
                    ? undefined
                    : t("channels.bindModel")
              }
            >
              <Plus className="h-4 w-4" />
            </Button>
          </div>

          {showInlineBindForm && (
            <div className="mb-4 rounded-lg border border-primary/30 bg-primary/5 p-4 space-y-4">
              {/* Model selector */}
              <Field label={t("channels.selectModel")}>
                <ModelPicker
                  value={inlineBindForm.modelId}
                  onChange={handleModelSelect}
                  providers={providers}
                  models={models}
                  availableModels={availableModelIds}
                  mode="id"
                  placeholder={t("channels.selectModelPlaceholder")}
                />
              </Field>

              {/* Upstream name */}
              <Field label={t("channels.upstreamName")}>
                <Input
                  value={inlineBindForm.upstreamName}
                  onChange={(e) =>
                    setInlineBindForm((f) => ({ ...f, upstreamName: e.target.value }))
                  }
                />
              </Field>

              {/* Pricing type */}
              <Field label={t("channels.pricingType")}>
                <Select
                  value={inlineBindForm.pricingType}
                  onValueChange={(v) =>
                    setInlineBindForm((f) => ({
                      ...f,
                      pricingType: v as "per_token" | "tiered",
                    }))
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="per_token">
                      {t("channels.pricingPerToken")}
                    </SelectItem>
                    <SelectItem value="tiered">
                      {t("channels.pricingTiered")}
                    </SelectItem>
                  </SelectContent>
                </Select>
              </Field>

              {/* PerToken form */}
              {inlineBindForm.pricingType === "per_token" && (
                <div className="space-y-3 pl-3 border-l-2 border-primary/20">
                  <div className="grid grid-cols-2 gap-3">
                    <Field label={t("channels.inputPrice")}>
                      <Input
                        type="number"
                        step="any"
                        value={inlineBindForm.priceInput}
                        onChange={(e) =>
                          setInlineBindForm((f) => ({ ...f, priceInput: e.target.value }))
                        }
                      />
                    </Field>
                    <Field label={t("channels.outputPrice")}>
                      <Input
                        type="number"
                        step="any"
                        value={inlineBindForm.priceOutput}
                        onChange={(e) =>
                          setInlineBindForm((f) => ({ ...f, priceOutput: e.target.value }))
                        }
                      />
                    </Field>
                  </div>
                  <div className="grid grid-cols-2 gap-3">
                    <Field label={t("channels.cacheWritePrice")}>
                      <Input
                        type="number"
                        step="any"
                        value={inlineBindForm.cacheWritePrice}
                        onChange={(e) =>
                          setInlineBindForm((f) => ({
                            ...f,
                            cacheWritePrice: e.target.value,
                          }))
                        }
                      />
                    </Field>
                    <Field label={t("channels.cacheReadPrice")}>
                      <Input
                        type="number"
                        step="any"
                        value={inlineBindForm.cacheReadPrice}
                        onChange={(e) =>
                          setInlineBindForm((f) => ({
                            ...f,
                            cacheReadPrice: e.target.value,
                          }))
                        }
                      />
                    </Field>
                  </div>
                </div>
              )}

              {/* Tiered form */}
              {inlineBindForm.pricingType === "tiered" && (
                <div className="space-y-3 pl-3 border-l-2 border-primary/20">
                  {inlineBindForm.tiers.map((tier, index) => (
                    <div
                      key={index}
                      className="rounded border border-border p-3 space-y-2"
                    >
                      <div className="flex items-center justify-between">
                        <span className="text-xs font-medium">
                          {t("channels.tier")} #{index + 1}
                        </span>
                        {inlineBindForm.tiers.length > 1 && (
                          <Button
                            variant="ghost"
                            size="icon-xs"
                            onClick={() => removeTier(index)}
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </Button>
                        )}
                      </div>
                      <Field label={t("channels.tierUpTo")}>
                        <Input
                          type="number"
                          value={tier.upTo}
                          placeholder={
                            index === inlineBindForm.tiers.length - 1
                              ? t("channels.unlimited")
                              : ""
                          }
                          onChange={(e) => {
                            const newTiers = [...inlineBindForm.tiers];
                            newTiers[index] = { ...newTiers[index], upTo: e.target.value };
                            setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                          }}
                        />
                      </Field>
                      <div className="grid grid-cols-2 gap-2">
                        <Field label={t("channels.inputPrice")}>
                          <Input
                            type="number"
                            step="any"
                            value={tier.priceInput}
                            onChange={(e) => {
                              const newTiers = [...inlineBindForm.tiers];
                              newTiers[index] = {
                                ...newTiers[index],
                                priceInput: e.target.value,
                              };
                              setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                            }}
                          />
                        </Field>
                        <Field label={t("channels.outputPrice")}>
                          <Input
                            type="number"
                            step="any"
                            value={tier.priceOutput}
                            onChange={(e) => {
                              const newTiers = [...inlineBindForm.tiers];
                              newTiers[index] = {
                                ...newTiers[index],
                                priceOutput: e.target.value,
                              };
                              setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                            }}
                          />
                        </Field>
                      </div>
                      <div className="grid grid-cols-2 gap-2">
                        <Field label={t("channels.cacheWritePrice")}>
                          <Input
                            type="number"
                            step="any"
                            value={tier.cacheWritePrice}
                            onChange={(e) => {
                              const newTiers = [...inlineBindForm.tiers];
                              newTiers[index] = {
                                ...newTiers[index],
                                cacheWritePrice: e.target.value,
                              };
                              setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                            }}
                          />
                        </Field>
                        <Field label={t("channels.cacheReadPrice")}>
                          <Input
                            type="number"
                            step="any"
                            value={tier.cacheReadPrice}
                            onChange={(e) => {
                              const newTiers = [...inlineBindForm.tiers];
                              newTiers[index] = {
                                ...newTiers[index],
                                cacheReadPrice: e.target.value,
                              };
                              setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                            }}
                          />
                        </Field>
                      </div>
                    </div>
                  ))}
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={addTier}
                    className="w-full"
                  >
                    <Plus className="h-3.5 w-3.5 mr-1" />
                    {t("channels.addTier")}
                  </Button>
                </div>
              )}

              {/* Currency (common to both pricing types) */}
              <Field label={t("channels.currency")}>
                <Select
                  value={inlineBindForm.currency}
                  onValueChange={(v) =>
                    setInlineBindForm((f) => ({
                      ...f,
                      currency: v as "USD" | "CNY",
                    }))
                  }
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="USD">USD</SelectItem>
                    <SelectItem value="CNY">CNY</SelectItem>
                  </SelectContent>
                </Select>
              </Field>

              {/* Base URL (informational) */}
              <Field label={t("channels.baseUrl")}>
                <Input value={extractBaseUrl(selectedChannel?.protocols || "", selectedChannel?.baseUrl)} readOnly disabled />
              </Field>

              {/* Protocol (multi-select) */}
              <Field label={t("channels.protocolLabel")}>
                {(() => {
                  const channelProts: { protocol: string; path: string; baseUrl?: string }[] = (() => {
                    try {
                      return JSON.parse(selectedChannel?.protocols || "[]");
                    } catch {
                      return [];
                    }
                  })();
                  const fallbackProts = channelProts.length > 0
                    ? channelProts
                    : [
                        { protocol: "anthropic_messages", path: "/v1/messages" },
                        { protocol: "openai_chat", path: "/v1/chat/completions" },
                      ];
                  return (
                    <div className="space-y-1.5 rounded border border-border p-3">
                      {fallbackProts.map((p, i) => {
                        const isChecked = inlineBindForm.selectedProtocols.includes(p.protocol);
                        return (
                          <label
                            key={i}
                            className="flex items-center gap-2 cursor-pointer"
                          >
                            <Checkbox
                              checked={isChecked}
                              onCheckedChange={(checked) => {
                                setInlineBindForm((f) => ({
                                  ...f,
                                  selectedProtocols: checked
                                    ? [...f.selectedProtocols, p.protocol]
                                    : f.selectedProtocols.filter((pr) => pr !== p.protocol),
                                }));
                              }}
                            />
                            <span className="text-sm">
                              {tProtocol(p.protocol, t)}
                            </span>
                          </label>
                        );
                      })}
                    </div>
                  );
                })()}
              </Field>

              {/* Action buttons */}
              <div className="flex justify-end gap-2 pt-2 border-t border-border">
                <Button
                  variant="outline"
                  onClick={() => {
                    setShowInlineBindForm(false);
                    resetInlineBindForm();
                  }}
                >
                  {t("common.cancel")}
                </Button>
                <Button
                  onClick={() => { void handleCreateInlineBinding(); }}
                  disabled={!inlineBindForm.modelId || createBinding.isPending}
                >
                  {createBinding.isPending ? (
                    <Spinner className="h-4 w-4" />
                  ) : (
                    <Plus className="h-4 w-4" />
                  )}
                  {t("common.create")}
                </Button>
              </div>
            </div>
          )}

          {/* Existing bound models list */}
          {channelBoundModels.length === 0 ? (
            <div className="rounded-lg border border-border bg-muted/30 px-4 py-6 text-center text-sm text-muted-foreground">
              {t("channels.noModels")}
            </div>
          ) : (
            <div className="rounded-lg border border-border bg-muted/50 divide-y divide-border">
              {channelBoundModels.map((cm) => {
                const {
                  displayName,
                  displayCurrency,
                  displayInput,
                  displayOutput,
                } = resolveBindingDisplay(cm, models, t("channels.unknown"));
                const isEditing = channelBindingEditingId === cm.modelId;

                return (
                  <div key={cm.modelId} className="px-3 py-2">
                    <div className="flex items-center justify-between">
                      <div className="min-w-0 flex-1">
                        <p className="text-sm font-medium truncate" title={displayName}>
                          {displayName}
                        </p>
                        <p className="text-xs text-muted-foreground">
                          {displayCurrency === "CNY" ? "¥" : "$"}
                          {displayInput}/M in · {displayCurrency === "CNY" ? "¥" : "$"}
                          {displayOutput}/M out
                        </p>
                      </div>
                      <div className="flex items-center gap-1 ml-2">
                        <Button
                          variant="ghost"
                          size="icon-xs"
                          onClick={() => {
                            if (isEditing) {
                              void handleSaveChannelBinding();
                            } else {
                              handleStartEditChannelBinding(cm);
                            }
                          }}
                          title={isEditing ? (t("common.save") ?? "Save") : (t("common.edit") ?? "Edit")}
                        >
                          {isEditing ? (
                            <Save className="h-3.5 w-3.5" />
                          ) : (
                            <Edit2 className="h-3.5 w-3.5" />
                          )}
                        </Button>
                        <Button
                          variant="ghost"
                          size="icon-xs"
                          onClick={() => setDeletingChannelBindingId(cm.modelId)}
                          title={t("common.delete") ?? "Delete"}
                          className="text-destructive hover:text-destructive"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </Button>
                      </div>
                    </div>

                    {/* Inline edit form */}
                    {isEditing && (
                      <div className="mt-2 space-y-2 rounded-lg border border-primary/30 bg-primary/5 p-2">
                        <Field label={t("channels.upstreamName") ?? "Upstream Name"}>
                          <Input
                            value={channelBindingEditForm.upstreamName}
                            onChange={(e) =>
                              setChannelBindingEditForm((f) => ({ ...f, upstreamName: e.target.value }))
                            }
                            placeholder={displayName}
                          />
                        </Field>
                        <div className="grid grid-cols-2 gap-2">
                          <Field label={t("channels.inputPrice") ?? "Input $/M"}>
                            <Input
                              type="number"
                              step="any"
                              value={channelBindingEditForm.priceInput}
                              onChange={(e) =>
                                setChannelBindingEditForm((f) => ({ ...f, priceInput: e.target.value }))
                              }
                            />
                          </Field>
                          <Field label={t("channels.outputPrice") ?? "Output $/M"}>
                            <Input
                              type="number"
                              step="any"
                              value={channelBindingEditForm.priceOutput}
                              onChange={(e) =>
                                setChannelBindingEditForm((f) => ({ ...f, priceOutput: e.target.value }))
                              }
                            />
                          </Field>
                        </div>
                        <div className="grid grid-cols-2 gap-2">
                          <Field label={t("channels.currency") ?? "Currency"}>
                            <Select
                              value={channelBindingEditForm.currency}
                              onValueChange={(v) =>
                                setChannelBindingEditForm((f) => ({ ...f, currency: v }))
                              }
                            >
                              <SelectTrigger><SelectValue /></SelectTrigger>
                              <SelectContent>
                                <SelectItem value="USD">USD</SelectItem>
                                <SelectItem value="CNY">CNY</SelectItem>
                              </SelectContent>
                            </Select>
                          </Field>
                          <Field label={t("channels.protocolLabel") ?? "Protocols"}>
                            {(() => {
                              const channelProts: { protocol: string; path: string }[] = (() => {
                                try {
                                  return JSON.parse(selectedChannel?.protocols || "[]") as {
                                    protocol: string;
                                    path: string;
                                  }[];
                                } catch {
                                  return [];
                                }
                              })();
                              const opts = channelProts.length > 0
                                ? channelProts
                                : [
                                    { protocol: "anthropic_messages", path: "/v1/messages" },
                                    { protocol: "openai_chat", path: "/v1/chat/completions" },
                                  ];
                              return (
                                <div className="space-y-1.5">
                                  {opts.map((p, i) => (
                                    <label
                                      key={i}
                                      className="flex items-center gap-2 cursor-pointer text-sm"
                                    >
                                      <Checkbox
                                        checked={channelBindingEditForm.selectedProtocols.includes(p.protocol)}
                                        onCheckedChange={(checked) => {
                                          setChannelBindingEditForm((f) => ({
                                            ...f,
                                            selectedProtocols: checked
                                              ? [...f.selectedProtocols, p.protocol]
                                              : f.selectedProtocols.filter((v) => v !== p.protocol),
                                          }));
                                        }}
                                      />
                                      <span>{tProtocol(p.protocol, t)}</span>
                                    </label>
                                  ))}
                                </div>
                              );
                            })()}
                          </Field>
                        </div>
                        <div className="flex justify-end gap-2 pt-1">
                          <Button
                            variant="outline"
                            size="sm"
                            onClick={() => setChannelBindingEditingId(null)}
                          >
                            {t("common.cancel") ?? "Cancel"}
                          </Button>
                        </div>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Quota info */}
        <div>
          <p className="mb-1 text-xs font-medium text-muted-foreground">
            {t("channels.quota")}
          </p>
          <div className="rounded-lg border border-border bg-muted/50 p-3 space-y-2">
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

        {/* Status & metadata */}
        <div>
          <p className="mb-1 text-xs font-medium text-muted-foreground">
            {t("channels.statusLabel")}
          </p>
          <div className="rounded-lg border border-border bg-muted/50 p-3 space-y-2">
            <DetailItem label={t("channels.enabled")}>
              {selectedChannel.enabled
                ? t("channels.yes")
                : t("channels.no")}
            </DetailItem>
            <DetailItem label={t("channels.apiKeyRef")}>
              <span className="font-mono text-xs text-muted-foreground">
                {selectedChannel.apiKeyRef
                  ? `${selectedChannel.apiKeyRef.slice(0, 6)}***${selectedChannel.apiKeyRef.slice(-4)}`
                  : t("channels.none")}
              </span>
            </DetailItem>
            {selectedChannel.cooldownUntil && (
              <DetailItem label={t("channels.cooldownUntil")}>
                <span className="flex items-center gap-1 text-xs text-amber-400">
                  <Clock className="h-3 w-3" />
                  {formatTimestamp(selectedChannel.cooldownUntil)}
                </span>
              </DetailItem>
            )}
            <DetailItem label={t("channels.created")}>
              <span className="text-xs text-muted-foreground">
                {formatTimestamp(selectedChannel.createdAt)}
              </span>
            </DetailItem>
          </div>
        </div>

        {/* Action buttons */}
        <div className="flex items-center gap-2 pt-2 border-t border-border">
          <Button
            variant="ghost"
            size="sm"
            onClick={() => handleTestChannel(selectedChannel.id)}
            disabled={testConnection.isPending}
          >
            {testConnection.isPending &&
            testConnection.variables === selectedChannel.id ? (
              <>
                <RefreshCw className="h-3.5 w-3.5 animate-spin" />{" "}
                {t("channels.testing") ?? "测试中..."}
              </>
            ) : (
              <>
                <FlaskConical className="h-3.5 w-3.5" />{" "}
                {t("channels.testConnection")}
              </>
            )}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              const url = extractBaseUrl(selectedChannel.protocols, selectedChannel.baseUrl);
              if (url) void navigator.clipboard?.writeText(url);
            }}
          >
            <Copy className="h-3.5 w-3.5" />
            {t("channels.copyUrl")}
          </Button>
        </div>

        {/* Test results */}
        {testResults[selectedChannel.id] &&
          (() => {
            const r = testResults[selectedChannel.id];
            return (
              <Card
                className={
                  r.success
                    ? "border-emerald-500/30 bg-emerald-950/20"
                    : "border-destructive/30 bg-destructive/10"
                }
              >
                <CardContent className="p-3 space-y-1.5">
                  <div className="flex items-center justify-between">
                    <span className="flex items-center gap-1.5 text-sm font-medium">
                      {r.success ? (
                        <span className="text-emerald-400">
                          {t("channels.connectionSuccess") ??
                            "✅ 连接成功"}
                        </span>
                      ) : (
                        <span className="text-destructive">
                          {t("channels.connectionFailed") ??
                            "❌ 连接失败"}
                        </span>
                      )}
                    </span>
                    {r.latencyMs > 0 && (
                      <span className="text-xs text-muted-foreground">
                        {r.latencyMs}ms
                      </span>
                    )}
                  </div>
                  <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
                    <div className="flex justify-between">
                      <span className="text-muted-foreground">
                        {t("channels.statusLabel")}
                      </span>
                      <span>{r.message}</span>
                    </div>
                    <div className="flex justify-between">
                      <span className="text-muted-foreground">
                        {t("channels.latency") ?? "延迟"}
                      </span>
                      <span>{r.latencyMs > 0 ? `${r.latencyMs}ms` : "-"}</span>
                    </div>
                    <div className="flex justify-between col-span-2">
                      <span className="text-muted-foreground">
                        {t("channels.testTime") ?? "测试时间"}
                      </span>
                      <span>{r.timestamp.toLocaleString()}</span>
                    </div>
                  </div>
                </CardContent>
              </Card>
            );
          })()}
      </div>
    );
  }

  // ── Main Render ──

  return (
    <div className="space-y-6">
      {/* Top bar */}
      <div className="flex items-center justify-end gap-2">
        <Button
          variant="outline"
          size="sm"
          onClick={() => {
            void queryClient.invalidateQueries({ queryKey: queryKeys.channels.lists() });
            void queryClient.invalidateQueries({ queryKey: queryKeys.providers.lists() });
            void queryClient.invalidateQueries({ queryKey: queryKeys.models.lists() });
            void queryClient.invalidateQueries({ queryKey: queryKeys.channels.allBindings });
          }}
        >
          <RefreshCw className="h-4 w-4" />
        </Button>
      </div>

      {/* Tab bar */}
      <Tabs value={activeTab} onValueChange={(v) => setActiveTab(v as Tab)}>
        <TabsList className="justify-start">
          <TabsTrigger value="channels">
            {t("channels.channels")} ({channels.length})
          </TabsTrigger>
          <TabsTrigger value="models">
            {t("channels.models")} ({models.length})
          </TabsTrigger>
        </TabsList>

        {isLoading ? (
          <div className="flex items-center justify-center py-16">
            <Spinner />
          </div>
        ) : (
          <>
            <TabsContent value="models" className="mt-0">
        {/* Models Tab (Provider Sidebar + Model List + Detail) */}
        <div className="grid gap-0 lg:grid-cols-[220px_1fr]">
          {/* Provider Sidebar */}
          <section className="space-y-3 border border-border rounded-xl bg-card overflow-hidden p-4">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                {t("channels.providers")} ({providers.length})
              </h3>
              <Button
                variant="ghost"
                size="icon-xs"
                onClick={handleOpenCreateProvider}
                title={t("channels.newProvider") ?? "新建供应商"}
              >
                <Plus className="h-3.5 w-3.5" />
              </Button>
            </div>

            {/* "All" filter */}
            <div
              onClick={() => setSelectedProviderId(null)}
              className={`flex items-center justify-between rounded-lg border px-4 py-3 cursor-pointer transition-colors ${
                selectedProviderId === null
                  ? "border-primary/50 bg-primary/10"
                  : "border-border bg-card hover:border-muted-foreground/30"
              }`}
            >
              <div>
                <p className="text-sm font-medium">{t("channels.all")}</p>
                <p className="text-xs text-muted-foreground">
                  {t("channels.models_count", { count: models.length })}
                </p>
              </div>
            </div>

            {providers.length === 0 ? (
              <EmptyState
                icon={Shield}
                title={t("channels.noProviders") ?? "No providers"}
              />
            ) : (
              <div className="space-y-2">
                {providers.map((p) => (
                  <div
                    key={p.id}
                    onClick={() =>
                      setSelectedProviderId(
                        selectedProviderId === p.id ? null : p.id,
                      )
                    }
                    className={`group flex items-center justify-between rounded-lg border px-4 py-3 cursor-pointer transition-colors ${
                      selectedProviderId === p.id
                        ? "border-primary/50 bg-primary/10"
                        : "border-border bg-card hover:border-muted-foreground/30"
                    }`}
                  >
                    <div>
                      <p className="text-sm font-medium">{p.name}</p>
                      <p className="text-xs text-muted-foreground">
                        {t("channels.models_count", {
                          count: models.filter((m) => m.providerId === p.id)
                            .length,
                        })}
                      </p>
                    </div>
                    <div className="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 transition-opacity">
                      <Button
                        variant="ghost"
                        size="icon-xs"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleOpenEditProvider(p);
                        }}
                        title={t("common.edit") ?? "Edit"}
                      >
                        <Edit2 className="h-3 w-3" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon-xs"
                        onClick={(e) => {
                          e.stopPropagation();
                          setDeletingProvider(p);
                        }}
                        title={t("common.delete") ?? "Delete"}
                        className="text-destructive hover:text-destructive"
                      >
                        <Trash2 className="h-3 w-3" />
                      </Button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          {/* Model List + Detail Panel */}
          <div className="grid gap-0 lg:grid-cols-2">
            {/* Model List */}
            <section className="border border-border rounded-xl bg-card overflow-hidden lg:rounded-r-none lg:ml-[-1px]">
              <div className="border-b border-border px-4 py-3">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                      {selectedProviderId
                        ? `${t("channels.models")} (${visibleModels.length})`
                        : `${t("channels.models")} (${models.length})`}
                    </h3>
                    {selectedProviderId && (
                      <Button
                        variant="ghost"
                        size="xs"
                        onClick={() => setSelectedProviderId(null)}
                        className="text-xs"
                      >
                        {t("channels.clear")}
                      </Button>
                    )}
                  </div>
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    onClick={handleOpenCreateModel}
                    title={t("channels.newModel") ?? "新建模型"}
                  >
                    <Plus className="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>

              {visibleModels.length === 0 ? (
                <EmptyState
                  icon={Shield}
                  title={t("channels.noModels") ?? "No models"}
                />
              ) : (
                <div className="divide-y divide-border overflow-y-auto max-h-[60vh]">
                  {visibleModels.map((m) => (
                    <button
                      key={m.id}
                      onClick={() => {
                        const nextId =
                          selectedModelId === m.id ? null : m.id;
                        setSelectedModelId(nextId);
                        if (nextId)
                          localStorage.setItem(LS_SELECTED_MODEL, nextId);
                        setSelectedChannelId(null);
                      }}
                      className={`w-full px-4 py-3 text-left transition-colors hover:bg-accent/40 ${
                        selectedModelId === m.id ? "bg-accent/60" : ""
                      }`}
                    >
                      <div className="flex items-center justify-between">
                        <p className="text-sm font-medium">{m.clientName}</p>
                        <ChevronRight className="h-3.5 w-3.5 text-muted-foreground" />
                      </div>
                      <div className="mt-1 flex items-center gap-2">
                        <Badge variant="outline">
                          {formatContext(m.contextWindow)}{" "}
                          {t("channels.contextWindow")}
                        </Badge>
                      </div>
                      <p className="mt-1 text-xs text-muted-foreground">
                        {m.currency === "CNY" ? "¥" : "$"}
                        {Number(m.priceInput).toFixed(2)}/M in &middot;{" "}
                        {m.currency === "CNY" ? "¥" : "$"}
                        {Number(m.priceOutput).toFixed(2)}/M out
                      </p>
                      <p className="text-xs text-muted-foreground">
                        {t("channels.channels_count", {
                          count: m.channelCount,
                        })}
                      </p>
                    </button>
                  ))}
                </div>
              )}
            </section>

            {/* Model Detail Panel */}
            <section className="border border-border rounded-xl bg-card overflow-hidden lg:rounded-l-none lg:ml-[-1px]">
              <div className="border-b border-border px-4 py-3">
                <p className="text-xs font-medium text-muted-foreground">
                  {selectedModelId
                    ? (selectedModel?.clientName ??
                        t("channels.modelDetail"))
                    : t("channels.modelDetail")}
                </p>
              </div>
              <div className="overflow-y-auto max-h-[60vh]">
                {!selectedModel ? (
                  <EmptyState
                    icon={Shield}
                    title={
                      t("channels.selectModelForDetail") ??
                      "Select a model to view details"
                    }
                  />
                ) : selectedChannel && focusModelBinding ? (
                  renderBindingDetail()
                ) : (
                  renderModelDetail()
                )}
              </div>
            </section>
          </div>
        </div>
            </TabsContent>
            <TabsContent value="channels" className="mt-0">
        {/* Channels Tab (List + Detail) */}
        <div className="grid gap-0 lg:grid-cols-5">
          {/* Channel List */}
          <section className="lg:col-span-2 border border-border rounded-xl bg-card overflow-hidden">
            <div className="border-b border-border px-4 py-3">
              <div className="flex items-center justify-between">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  {t("channels.channels")} ({channels.length})
                </h3>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  onClick={() => setCreateChannelDialogOpen(true)}
                  title={t("channels.newChannel") ?? "New Channel"}
                >
                  <Plus className="h-4 w-4" />
                </Button>
              </div>
            </div>

            {channels.length === 0 ? (
              <EmptyState
                icon={Shield}
                title={t("channels.noChannels") ?? "No channels"}
              />
            ) : (
              <div className="divide-y divide-border overflow-y-auto max-h-[60vh]">
                {channels
                  .sort((a, b) => {
                    const o: Record<string, number> = {
                      Healthy: 0,
                      Degraded: 1,
                      Cooldown: 2,
                      Unavailable: 3,
                    };
                    return (
                      (o[a.healthStatus] ?? 0) -
                        (o[b.healthStatus] ?? 0) ||
                      a.priority - b.priority
                    );
                  })
                  .map((c) => (
                    <button
                      key={c.id}
                      onClick={() => {
                        const nextId =
                          selectedChannelId === c.id ? null : c.id;
                        setSelectedChannelId(nextId);
                        if (nextId)
                          localStorage.setItem(
                            LS_SELECTED_CHANNEL,
                            nextId,
                          );
                        setFocusModelId(null);
                        setEditingChannel(false);
                      }}
                      className={`w-full px-4 py-3 text-left transition-colors hover:bg-accent/40 ${
                        selectedChannelId === c.id ? "bg-accent/60" : ""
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
                          <ChevronRight className="h-3.5 w-3.5 text-muted-foreground" />
                        </div>
                      </div>
                      <p className="mt-1 text-xs text-muted-foreground">
                        {tProtocol(c.protocol, t)} &middot;{" "}
                        {tBilling(c.billingType, t)} &middot; P{c.priority}
                      </p>
                      <p className="text-xs text-muted-foreground truncate">
                        {extractBaseUrl(c.protocols, c.baseUrl)}
                      </p>
                    </button>
                  ))}
              </div>
            )}
          </section>

          {/* Channel Detail Panel */}
          <section className="lg:col-span-3 border border-border rounded-xl bg-card overflow-hidden lg:ml-[-1px] lg:rounded-l-none">
            <div className="border-b border-border px-4 py-3">
              <p className="text-xs font-medium text-muted-foreground">
                {t("channels.channelDetail") ?? "Channel Detail"}
              </p>
            </div>
            <div className="overflow-y-auto max-h-[60vh]">
              {!selectedChannel ? (
                <EmptyState
                  icon={Shield}
                  title={
                    t("channels.selectChannelForDetail") ??
                    "Select a channel to view details"
                  }
                />
              ) : (
                renderChannelDetail()
              )}
            </div>
          </section>
        </div>
            </TabsContent>
          </>
        )}
      </Tabs>

      {/* ═══════════ Provider Dialog (Create/Edit) ═══════════ */}
      <Dialog open={providerDialogOpen} onOpenChange={setProviderDialogOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {editingProvider
                ? (t("channels.editProvider") ?? "编辑供应商")
                : (t("channels.newProvider") ?? "新建供应商")}
            </DialogTitle>
            <DialogDescription>
              {editingProvider
                ? (t("channels.editProviderDesc") ??
                    "修改供应商名称")
                : (t("channels.newProviderDesc") ??
                    "创建一个新的模型供应商")}
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-4">
            <div className="space-y-2">
              <Label htmlFor="provider-name">
                {t("channels.providerName") ?? "供应商名称"}
              </Label>
              <Input
                id="provider-name"
                value={providerName}
                onChange={(e) => setProviderName(e.target.value)}
                placeholder={
                  t("channels.providerNamePlaceholder") ??
                  "例如: OpenAI, Anthropic"
                }
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleSaveProvider();
                }}
              />
            </div>
          </div>
          <DialogFooter>
            <Button
              variant="outline"
              onClick={() => setProviderDialogOpen(false)}
            >
              {t("common.cancel")}
            </Button>
            <Button
              onClick={handleSaveProvider}
              disabled={
                !providerName.trim() ||
                createProvider.isPending ||
                updateProvider.isPending
              }
            >
              {(createProvider.isPending || updateProvider.isPending) ? (
                <Spinner className="h-4 w-4" />
              ) : null}
              {editingProvider
                ? (t("common.save") ?? "保存")
                : (t("common.create") ?? "创建")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* ═══════════ Provider Delete Confirm ═══════════ */}
      <ConfirmDeleteDialog
        open={deletingProvider !== null}
        onOpenChange={(open) => {
          if (!open) setDeletingProvider(null);
        }}
        title={
          t("channels.deleteProviderTitle") ??
          `删除供应商 "${deletingProvider?.name ?? ""}"`
        }
        description={
          t("channels.deleteProviderDesc") ??
          "删除供应商后，其下所有模型将被联级删除，此操作不可撤销。"
        }
        onConfirm={handleDeleteProvider}
        isPending={deleteProvider.isPending}
      />

      {/* ═══════════ Model Dialog (Create) ═══════════ */}
      <Dialog open={modelDialogOpen} onOpenChange={setModelDialogOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {t("channels.newModel") ?? "新建模型"}
            </DialogTitle>
            <DialogDescription>
              {t("channels.newModelDesc") ??
                "创建一个新的模型配置"}
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-3">
            <div className="space-y-2">
              <Label htmlFor="model-provider">
                {t("channels.formProvider")}
              </Label>
              <Select
                value={modelForm.providerId}
                onValueChange={(v) =>
                  setModelForm((f) => ({ ...f, providerId: v }))
                }
              >
                <SelectTrigger id="model-provider" className="w-full">
                  <SelectValue
                    placeholder={
                      t("channels.selectProvider") ?? "选择供应商"
                    }
                  />
                </SelectTrigger>
                <SelectContent>
                  {providers.map((p) => (
                    <SelectItem key={p.id} value={p.id}>
                      {p.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="space-y-2">
              <Label htmlFor="model-clientName">
                {t("channels.formClientName")}
              </Label>
              <Input
                id="model-clientName"
                value={modelForm.clientName}
                onChange={(e) =>
                  setModelForm((f) => ({ ...f, clientName: e.target.value }))
                }
                placeholder="gpt-4o, claude-sonnet-4-20250514"
              />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-2">
                <Label htmlFor="model-priceInput">
                  {t("channels.inputPrice") ?? "Input $/M"}
                </Label>
                <Input
                  id="model-priceInput"
                  type="number"
                  step="any"
                  value={modelForm.priceInput}
                  onChange={(e) =>
                    setModelForm((f) => ({
                      ...f,
                      priceInput: e.target.value,
                    }))
                  }
                />
              </div>
              <div className="space-y-2">
                <Label htmlFor="model-priceOutput">
                  {t("channels.outputPrice") ?? "Output $/M"}
                </Label>
                <Input
                  id="model-priceOutput"
                  type="number"
                  step="any"
                  value={modelForm.priceOutput}
                  onChange={(e) =>
                    setModelForm((f) => ({
                      ...f,
                      priceOutput: e.target.value,
                    }))
                  }
                />
              </div>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-2">
                <Label htmlFor="model-currency">
                  {t("channels.currency") ?? "Currency"}
                </Label>
                <Select
                  value={modelForm.currency}
                  onValueChange={(v) =>
                    setModelForm((f) => ({ ...f, currency: v }))
                  }
                >
                  <SelectTrigger id="model-currency">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="CNY">CNY</SelectItem>
                    <SelectItem value="USD">USD</SelectItem>
                  </SelectContent>
                </Select>
              </div>
              <div className="space-y-2">
                <Label htmlFor="model-context">
                  {t("channels.contextWindow") ?? "Context Window"}
                </Label>
                <Input
                  id="model-context"
                  type="number"
                  value={modelForm.contextWindow}
                  onChange={(e) =>
                    setModelForm((f) => ({
                      ...f,
                      contextWindow: e.target.value,
                    }))
                  }
                  placeholder="200000"
                />
              </div>
            </div>
          </div>
          <DialogFooter>
            <Button
              variant="outline"
              onClick={() => setModelDialogOpen(false)}
            >
              {t("common.cancel")}
            </Button>
            <Button
              onClick={handleSaveNewModel}
              disabled={
                !modelForm.providerId ||
                !modelForm.clientName.trim() ||
                createModel.isPending
              }
            >
              {createModel.isPending ? (
                <Spinner className="h-4 w-4" />
              ) : null}
              {t("common.create")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* ═══════════ Model Delete Confirm ═══════════ */}
      <ConfirmDeleteDialog
        open={deletingModelId !== null}
        onOpenChange={(open) => {
          if (!open) setDeletingModelId(null);
        }}
        title={
          t("channels.deleteModelTitle") ??
          `删除模型 "${
            models.find((m) => m.id === deletingModelId)?.clientName ?? ""
          }"`
        }
        description={
          t("channels.deleteModelDesc") ??
          "删除后，该模型的所有渠道绑定将被移除，此操作不可撤销。"
        }
        onConfirm={handleDeleteModel}
        isPending={deleteModelMutation.isPending}
      />

      {/* ═══════════ Channel Delete Confirm ═══════════ */}
      <ConfirmDeleteDialog
        open={deletingChannelId !== null}
        onOpenChange={(open) => {
          if (!open) setDeletingChannelId(null);
        }}
        title={
          t("channels.deleteChannelTitle") ??
          `删除渠道 "${selectedChannel?.name ?? ""}"`
        }
        description={
          t("channels.deleteChannelDesc") ??
          "删除后，该渠道的所有绑定将被移除，此操作不可撤销。"
        }
        onConfirm={handleDeleteChannel}
        isPending={deleteChannelMutation.isPending}
      />

      {/* ═══════════ Channel Create Dialog ═══════════ */}
      <Dialog open={createChannelDialogOpen} onOpenChange={setCreateChannelDialogOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("channels.newChannel") ?? "New Channel"}</DialogTitle>
            <DialogDescription>
              {t("channels.newChannelDesc") ?? "Create a new API channel connection"}
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-4">
            <div className="space-y-2">
              <Label>{t("channels.channelName") ?? "Channel Name"} *</Label>
              <Input
                value={newChannelForm.name}
                onChange={(e) => setNewChannelForm((f) => ({ ...f, name: e.target.value }))}
                placeholder={t("channels.channelNamePlaceholder") ?? "e.g. Anthropic Direct"}
              />
            </div>
            <div className="space-y-2">
              <Label>Base URL *</Label>
              <Input
                value={newChannelForm.baseUrl}
                onChange={(e) => setNewChannelForm((f) => ({ ...f, baseUrl: e.target.value }))}
                placeholder={t("channels.baseUrlPlaceholder") ?? "e.g. https://api.anthropic.com"}
              />
            </div>
            <div className="space-y-2">
              <Label>{t("channels.apiKey") ?? "API Key"}</Label>
              <Input
                type="password"
                value={newChannelForm.apiKey}
                onChange={(e) => setNewChannelForm((f) => ({ ...f, apiKey: e.target.value }))}
                placeholder={t("channels.apiKeyPlaceholder") ?? "sk-..."}
              />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-2">
              <Label>{t("channels.protocolLabel") ?? "Protocols"} *</Label>
              <div className="space-y-1.5">
                {([
                  { value: "anthropic_messages", label: "Anthropic Messages" },
                  { value: "openai_chat", label: "OpenAI Chat" },
                  { value: "openai_responses", label: "OpenAI Responses" },
                ] as const).map((p) => (
                  <label
                    key={p.value}
                    className="flex items-center gap-2 cursor-pointer text-sm"
                  >
                    <Checkbox
                      checked={newChannelForm.selectedProtocols.includes(p.value)}
                      onCheckedChange={(checked) => {
                        setNewChannelForm((f) => ({
                          ...f,
                          selectedProtocols: checked
                            ? [...f.selectedProtocols, p.value]
                            : f.selectedProtocols.filter((v) => v !== p.value),
                        }));
                      }}
                    />
                    {p.label}
                  </label>
                ))}
              </div>
            </div>
            <div className="space-y-2">
                <Label>{t("channels.billingLabel") ?? "Billing Type"} *</Label>
                <Select
                  value={newChannelForm.billingType}
                  onValueChange={(v) => setNewChannelForm((f) => ({ ...f, billingType: v as BillingType }))}
                >
                  <SelectTrigger><SelectValue /></SelectTrigger>
                  <SelectContent>
                    <SelectItem value="Metered">{t("channels.billingMetered")}</SelectItem>
                    <SelectItem value="FlatFee">{t("channels.billingFlatFee")}</SelectItem>
                  </SelectContent>
                </Select>
              </div>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-2">
                <Label>{t("channels.priority") ?? "Priority"} *</Label>
                <Input
                  type="number"
                  value={newChannelForm.priority}
                  onChange={(e) => setNewChannelForm((f) => ({ ...f, priority: e.target.value }))}
                  placeholder={t("channels.priorityPlaceholder")}
                />
              </div>
              <div className="space-y-2">
                <Label>{t("channels.monthlyQuota") ?? "Monthly Quota"}</Label>
                <Input
                  type="number"
                  value={newChannelForm.monthlyQuota}
                  onChange={(e) => setNewChannelForm((f) => ({ ...f, monthlyQuota: e.target.value }))}
                  placeholder={t("channels.monthlyQuotaPlaceholder")}
                />
                <p className="text-[11px] text-muted-foreground">
                  {t("channels.monthlyQuotaHint") ?? "Token limit per month. Leave empty for no limit."}
                </p>
              </div>
            </div>
            <div className="space-y-2">
              <Label>{t("channels.quotaPolicy") ?? "Quota Policy"}</Label>
              <Select
                value={newChannelForm.quotaPolicy}
                onValueChange={(v) => setNewChannelForm((f) => ({ ...f, quotaPolicy: v as QuotaPolicy }))}
              >
                <SelectTrigger><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="FallbackToMetered">{t("channels.quotaFallbackToMetered")}</SelectItem>
                  <SelectItem value="Block">{t("channels.quotaBlock")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setCreateChannelDialogOpen(false)}>
              {t("common.cancel") ?? "Cancel"}
            </Button>
            <Button onClick={handleCreateChannel} disabled={createChannelMutation.isPending}>
              {t("common.create") ?? "Create"}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* ═══════════ Channel Binding Delete Confirm ═══════════ */}
      <ConfirmDeleteDialog
        open={deletingChannelBindingId !== null}
        onOpenChange={(open) => { if (!open) setDeletingChannelBindingId(null); }}
        title={t("channels.deleteBindingConfirm") ?? "Delete this binding?"}
        description={t("channels.deleteBindingWarning") ?? "The model will no longer use this channel."}
        onConfirm={handleDeleteChannelBinding}
        isPending={deleteBinding.isPending}
      />
    </div>
  );
}
