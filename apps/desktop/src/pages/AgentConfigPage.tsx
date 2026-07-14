import { useTranslation } from "react-i18next";
import { useEffect, useRef, useState, useCallback, useMemo } from "react";
import { useQuery, useQueries, useMutation, useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import {
  Check,
  CheckCircle2,
  AlertTriangle,
  XCircle,
  ShieldCheck,
  RefreshCw,
  Settings2,
  Network,
  Key,
  ArrowRightLeft,
  Code2,
  Terminal,
  ChevronDown,
} from "lucide-react";
import {
  ACTIVE_AGENTS,
  listAgentConfigs,
  checkEnvironment,
  checkAgentBinaries,
  getClaudeCurrentSettings,
  applyProxyConfig,
  applyDirectConfig,
  listChannelModels,
  listModels,
  listProviders,
  downloadCliDeps,
  loadAgentConfig,
  applyCodexConfig,
  listModelAliases,
  getProxyStatus,
  getCodexConfig,
} from "../invoke";
import type {
  EnvCheckResult,
  AgentType,
  Channel,
} from "../invoke";
import ToolVersionCard from "../components/ToolVersionCard";
import { Spinner } from "../components/Spinner";
import { EmptyState } from "../components/EmptyState";
import { Button } from "../components/ui/button";
import { Badge } from "../components/ui/badge";
import { Card, CardContent } from "../components/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../components/ui/select";
import { Switch } from "../components/ui/switch";
import { queryKeys } from "../hooks/queryKeys";
import { useChannels } from "../hooks/useChannels";

function maskToken(token: string | undefined): string {
  if (!token) return "--";
  if (token.length <= 8) return token;
  return token.slice(0, 8) + "***";
}

function maskJsonContent(json: string): string {
  return json.replace(
    /"ANTHROPIC_AUTH_TOKEN"\s*:\s*"[^"]*"/g,
    '"ANTHROPIC_AUTH_TOKEN": "[REDACTED]"',
  );
}

/** Two-column model picker: left = providers, right = models for selected provider. */
function ModelPicker({
  value,
  onChange,
  providers,
  models,
  availableModels,
}: {
  value: string;
  onChange: (v: string) => void;
  providers: { id: string; name: string }[];
  models: { providerId: string; clientName: string }[];
  availableModels: string[];
}): React.JSX.Element {
  const [open, setOpen] = useState(false);
  const [activeProvider, setActiveProvider] = useState<string | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);

  // Build provider -> model names map (only models in availableModels)
  const availableSet = useMemo(
    () => new Set(availableModels),
    [availableModels],
  );
  const providerModels = useMemo(() => {
    const map = new Map<string, string[]>();
    for (const m of models) {
      if (!availableSet.has(m.clientName)) continue;
      if (!map.has(m.providerId)) map.set(m.providerId, []);
      map.get(m.providerId)!.push(m.clientName);
    }
    for (const arr of map.values()) arr.sort();
    return map;
  }, [models, availableSet]);

  // Only show providers that have available models
  const filteredProviders = useMemo(
    () => providers.filter((p) => (providerModels.get(p.id)?.length ?? 0) > 0),
    [providers, providerModels],
  );

  // Set first provider as active when opening
  useEffect(() => {
    if (open && !activeProvider && filteredProviders.length > 0) {
      setActiveProvider(filteredProviders[0].id);
    }
  }, [open, activeProvider, filteredProviders]);

  // Close on outside click
  useEffect(() => {
    if (!open) return;
    const handler = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, [open]);

  const currentModels = activeProvider
    ? providerModels.get(activeProvider) ?? []
    : [];

  return (
    <div ref={containerRef} className="relative">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className="w-full h-7 px-2 text-xs font-mono bg-background border rounded-md
                   flex items-center justify-between hover:border-foreground/30
                   transition-colors text-left"
      >
        <span className={value ? "" : "text-muted-foreground"}>
          {value || "选择模型"}
        </span>
        <ChevronDown className="size-3 shrink-0 opacity-50" />
      </button>

      {open && (
        <div
          className="absolute z-50 mt-1 w-[420px] h-[280px] bg-popover border rounded-md
                     shadow-lg flex overflow-hidden"
        >
          {/* Left: provider list */}
          <div className="w-[140px] border-r overflow-y-auto shrink-0 bg-muted/30">
            {filteredProviders.map((p) => (
              <button
                key={p.id}
                type="button"
                className={`w-full text-left px-2.5 py-1.5 text-xs truncate transition-colors
                  ${activeProvider === p.id
                    ? "bg-accent text-accent-foreground font-medium"
                    : "hover:bg-accent/50 text-muted-foreground"
                  }`}
                onMouseEnter={() => setActiveProvider(p.id)}
                onClick={() => setActiveProvider(p.id)}
              >
                {p.name}
                <span className="ml-1 text-[10px] opacity-50">
                  {providerModels.get(p.id)?.length ?? 0}
                </span>
              </button>
            ))}
          </div>

          {/* Right: model list */}
          <div className="flex-1 overflow-y-auto">
            {currentModels.length === 0 ? (
              <div className="flex items-center justify-center h-full text-xs text-muted-foreground">
                无可用模型
              </div>
            ) : (
              currentModels.map((name) => (
                <button
                  key={name}
                  type="button"
                  className={`w-full text-left px-2.5 py-1.5 text-xs font-mono truncate transition-colors
                    ${value === name
                      ? "bg-primary/10 text-primary font-medium"
                      : "hover:bg-accent/50"
                    }`}
                  onClick={() => {
                    onChange(name);
                    setOpen(false);
                  }}
                >
                  {name}
                  {value === name && (
                    <Check className="size-3 inline-block ml-1" />
                  )}
                </button>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function StatusBadge({ status }: { status: string }): React.JSX.Element {
  const { t } = useTranslation();
  const config = {
    Ready: {
      icon: CheckCircle2,
      variant: "outline" as const,
      className:
        "border-emerald-400/20 bg-emerald-400/10 text-emerald-400",
    },
    Partial: {
      icon: AlertTriangle,
      variant: "outline" as const,
      className: "border-amber-400/20 bg-amber-400/10 text-amber-400",
    },
    NotReady: {
      icon: XCircle,
      variant: "outline" as const,
      className: "border-red-400/20 bg-red-400/10 text-red-400",
    },
  }[status] ?? {
    icon: AlertTriangle,
    variant: "outline" as const,
    className: "",
  };

  const Icon = config.icon;
  const label =
    {
      Ready: t("agents.statusReady"),
      Partial: t("agents.statusPartial"),
      NotReady: t("agents.statusNotReady"),
    }[status] ?? status;

  return (
    <Badge variant={config.variant} className={`gap-1 ${config.className}`}>
      <Icon className="size-3" />
      {label}
    </Badge>
  );
}

export default function AgentConfigPage(): React.JSX.Element {
  const { t } = useTranslation();
  const queryClient = useQueryClient();

  // ── Local state ──────────────────────────────────────────────────────
  const [selectedAgent, setSelectedAgent] = useState<AgentType | null>(null);
  const [claudeMode, setClaudeMode] = useState<"proxy" | "direct">("proxy");
  const [codexMode, setCodexMode] = useState<"proxy" | "direct">("proxy");
  const [selectedChannelId, setSelectedChannelId] = useState("");
  const [depsInstalling, setDepsInstalling] = useState(false);
  const [depsMsg, setDepsMsg] = useState("");
  const [checking, setChecking] = useState(false);
  const [agentAutoSelected, setAgentAutoSelected] = useState(false);

  const [proxyKey, setProxyKey] = useState<string>("");
  const [proxyPort, setProxyPort] = useState<number>(11837);

  // Model mapping state
  const [modelMappings, setModelMappings] = useState([
    { label: "主模型", value: "claude-sonnet-4-6" },
    { label: "Haiku", value: "claude-haiku-4-5" },
    { label: "Sonnet", value: "claude-sonnet-4-6" },
    { label: "Opus", value: "claude-opus-4-7" },
  ]);

  const [codexModel, setCodexModel] = useState("gpt-5.5");

  // ── Queries ──────────────────────────────────────────────────────────

  // Agent configs
  const { data: configs = [], isLoading: configsLoading } = useQuery({
    queryKey: queryKeys.agents.configs,
    queryFn: listAgentConfigs,
  });

  // Auto-select first agent with hooks installed
  useEffect(() => {
    if (agentAutoSelected || configs.length === 0) return;
    const installed = configs.filter((x) => x.hooksInstalled);
    const first: AgentType =
      installed.length > 0
        ? (installed[0].agentType as AgentType)
        : "ClaudeCode";
    setSelectedAgent(first);
    setAgentAutoSelected(true);
  }, [configs, agentAutoSelected]);

  // Agent binaries
  const { data: binaries } = useQuery({
    queryKey: queryKeys.agents.binaries,
    queryFn: checkAgentBinaries,
  });

  const agentBinaries: Record<string, boolean> = useMemo(() => {
    if (!binaries) return {};
    const map: Record<string, boolean> = {};
    for (const [agent, installed] of binaries) {
      map[agent] = installed;
    }
    return map;
  }, [binaries]);

  // Proxy status
  const { data: proxyStatus } = useQuery({
    queryKey: ["proxy", "status"] as const,
    queryFn: getProxyStatus,
  });

  useEffect(() => {
    if (proxyStatus) {
      if (proxyStatus.proxyKey) setProxyKey(proxyStatus.proxyKey);
      if (proxyStatus.port) setProxyPort(proxyStatus.port);
    }
  }, [proxyStatus]);

  // Env checks for all active agents
  const envCheckQueries = useQueries({
    queries: ACTIVE_AGENTS.map((agent) => ({
      queryKey: queryKeys.agents.envCheck(agent),
      queryFn: () => checkEnvironment(agent),
      staleTime: Infinity,
    })),
  });

  const envChecks: Record<string, EnvCheckResult> = useMemo(() => {
    const map: Record<string, EnvCheckResult> = {};
    ACTIVE_AGENTS.forEach((agent, i) => {
      if (envCheckQueries[i]?.data) map[agent] = envCheckQueries[i].data;
    });
    return map;
  }, [envCheckQueries]);

  const selectedAgentIndex = useMemo(
    () =>
      selectedAgent
        ? ACTIVE_AGENTS.indexOf(selectedAgent)
        : -1,
    [selectedAgent],
  );
  const isEnvLoading =
    selectedAgentIndex >= 0
      ? (envCheckQueries[selectedAgentIndex]?.isLoading ?? false)
      : false;
  const isLoading = configsLoading || isEnvLoading;

  // Claude config
  const { data: claudeConfig } = useQuery({
    queryKey: queryKeys.agents.claudeConfig,
    queryFn: getClaudeCurrentSettings,
    enabled: selectedAgent === "ClaudeCode",
  });

  useEffect(() => {
    if (claudeConfig) {
      setClaudeMode(claudeConfig.mode === "direct" ? "direct" : "proxy");
    }
  }, [claudeConfig]);

  // Codex config
  const { data: codexConfigData } = useQuery({
    queryKey: queryKeys.agents.codexConfig,
    queryFn: getCodexConfig,
    enabled: selectedAgent === "Codex",
  });

  const codexAuthKeyStatus = codexConfigData?.authKeyStatus ?? "not_configured";

  useEffect(() => {
    if (codexConfigData?.model) setCodexModel(codexConfigData.model);
  }, [codexConfigData]);

  // Model aliases (Codex only)
  const { data: modelAliases = [] } = useQuery({
    queryKey: queryKeys.agents.modelAliases,
    queryFn: listModelAliases,
    enabled: selectedAgent === "Codex",
  });

  // Auto-select first alias for Codex
  useEffect(() => {
    if (
      selectedAgent === "Codex" &&
      modelAliases.length > 0 &&
      modelAliases.some((a) => a.targetModel)
    ) {
      const first = modelAliases.find((a) => a.targetModel);
      if (first) setCodexModel(first.aliasName);
    }
  }, [selectedAgent, modelAliases]);

  // Saved agent config (channel & model selections)
  const { data: savedConfig } = useQuery({
    queryKey: queryKeys.agents.savedConfig(selectedAgent ?? ""),
    queryFn: () => loadAgentConfig(selectedAgent!),
    enabled: !!selectedAgent,
  });

  useEffect(() => {
    if (!savedConfig) return;
    if (savedConfig.channelId) setSelectedChannelId(savedConfig.channelId);
    if (savedConfig.model)
      setModelMappings((prev) => {
        const next = [...prev];
        next[0] = { ...next[0], value: savedConfig.model! };
        return next;
      });
    if (savedConfig.haikuModel)
      setModelMappings((prev) => {
        const next = [...prev];
        next[1] = { ...next[1], value: savedConfig.haikuModel! };
        return next;
      });
    if (savedConfig.sonnetModel)
      setModelMappings((prev) => {
        const next = [...prev];
        next[2] = { ...next[2], value: savedConfig.sonnetModel! };
        return next;
      });
    if (savedConfig.opusModel)
      setModelMappings((prev) => {
        const next = [...prev];
        next[3] = { ...next[3], value: savedConfig.opusModel! };
        return next;
      });
  }, [savedConfig]);

  // Channels
  const { data: allChannelsData = [] } = useChannels();
  const channels: Channel[] = useMemo(
    () =>
      allChannelsData.filter(
        (c) => c.enabled && c.healthStatus === "Healthy",
      ),
    [allChannelsData],
  );

  // Channel model bindings (all)
  const { data: channelModelsData = [] } = useQuery({
    queryKey: queryKeys.channels.allBindings,
    queryFn: () =>
      listChannelModels().then((v) => (Array.isArray(v) ? v : [])),
  });

  // Models (available only)
  const { data: models = [] } = useQuery({
    queryKey: ["models", "available"] as const,
    queryFn: () =>
      listModels(undefined, true).then((v) =>
        Array.isArray(v) ? v : [],
      ),
  });
  const allModelNames = useMemo(
    () => models.map((m) => m.clientName).sort(),
    [models],
  );

  // Providers (for model grouping)
  const { data: providers = [] } = useQuery({
    queryKey: queryKeys.providers.all,
    queryFn: listProviders,
  });

  // ── Protocol helpers ─────────────────────────────────────────────────

  /** Agent type -> tokenless --agent argument name */
  const TOKENLESS_AGENT: Partial<Record<AgentType, string>> = {
    ClaudeCode: "claude",
    Cursor: "cursor",
    Windsurf: "windsurf",
    Cline: "cline",
    KiloCode: "kilo-code",
    Antigravity: "antigravity",
    Augment: "augment",
    GeminiCli: "gemini",
    Copilot: "copilot",
    OpenCode: "opencode",
    Hermes: "hermes",
    Pi: "pi",
    Codex: "codex",
    Openclaw: "openclaw",
  };

  const isHookAgent = (agent: AgentType | null): boolean => {
    if (!agent) return true;
    return agent !== "Codex";
  };

  const AGENT_PROTOCOL: Partial<Record<AgentType, string>> = {
    ClaudeCode: "anthropic_messages",
    Codex: "openai_responses",
  };

  const agentProtocol = selectedAgent
    ? (AGENT_PROTOCOL[selectedAgent] ?? "")
    : "";

  const channelBaseUrl = useMemo(() => {
    const selectedChannel = channels.find((c) => c.id === selectedChannelId);
    if (!selectedChannel?.protocols) return selectedChannel?.baseUrl ?? "";
    try {
      const arr = JSON.parse(selectedChannel.protocols) as Array<{
        protocol?: string;
        baseUrl?: string;
      }>;
      const match =
        arr.find((p) => p.protocol === agentProtocol) ?? arr[0];
      return match?.baseUrl || selectedChannel.baseUrl || "";
    } catch {
      return selectedChannel.baseUrl || "";
    }
  }, [channels, selectedChannelId, agentProtocol]);

  const channelSupportsProtocol = (protocols: string | undefined): boolean => {
    if (!protocols || !agentProtocol) return false;
    return protocols.includes(agentProtocol);
  };

  const bindingSupportsProtocol = (protocols: string): boolean => {
    if (!agentProtocol) return true;
    if (!protocols || protocols === "[]" || protocols === "null") return true;
    return protocols.includes(agentProtocol);
  };

  // Direct-mode filtered views
  const directModeChannels = useMemo(
    () =>
      channels.filter((c) =>
        channelSupportsProtocol(c.protocols || c.protocol),
      ),
    [channels, agentProtocol],
  );

  const protocolChannelIds = useMemo(
    () => new Set(directModeChannels.map((c) => c.id)),
    [directModeChannels],
  );

  const protocolModelNames = useMemo(
    () =>
      new Set(
        channelModelsData
          .filter(
            (b) =>
              protocolChannelIds.has(b.channelId) &&
              bindingSupportsProtocol(b.protocols),
          )
          .map((b) => b.upstreamName),
      ),
    [channelModelsData, protocolChannelIds, agentProtocol],
  );

  const directModeModelNames = useMemo(
    () => allModelNames.filter((n) => protocolModelNames.has(n)),
    [allModelNames, protocolModelNames],
  );

  // Available models based on mode + agent
  const availableModels = useMemo(() => {
    if (!selectedAgent) return allModelNames;

    const currentMode =
      selectedAgent === "Codex" ? codexMode : claudeMode;

    if (currentMode === "proxy") return allModelNames;

    // Direct mode
    if (!selectedChannelId) return directModeModelNames;

    return channelModelsData
      .filter(
        (b) =>
          b.channelId === selectedChannelId &&
          bindingSupportsProtocol(b.protocols),
      )
      .map((b) => b.upstreamName)
      .filter(Boolean)
      .sort();
  }, [
    selectedAgent,
    claudeMode,
    codexMode,
    selectedChannelId,
    allModelNames,
    directModeModelNames,
    channelModelsData,
  ]);

  // ── Display content (JSON config preview) ────────────────────────────

  const displayContent = useMemo(() => {
    const env: Record<string, string> = {};

    if (claudeMode === "proxy") {
      env["ANTHROPIC_BASE_URL"] = `http://127.0.0.1:${proxyPort}`;
      env["ANTHROPIC_AUTH_TOKEN"] = proxyKey || "(代理未启动)";
    } else {
      env["ANTHROPIC_BASE_URL"] = selectedChannelId
        ? channelBaseUrl
        : "(请选择渠道)";
      env["ANTHROPIC_AUTH_TOKEN"] = selectedChannelId
        ? `(渠道: ${channels.find((c) => c.id === selectedChannelId)?.name ?? ""})`
        : "(请选择渠道)";
    }
    env["ANTHROPIC_MODEL"] = modelMappings[0]?.value ?? "";
    env["ANTHROPIC_DEFAULT_HAIKU_MODEL"] = modelMappings[1]?.value ?? "";
    env["ANTHROPIC_DEFAULT_SONNET_MODEL"] = modelMappings[2]?.value ?? "";
    env["ANTHROPIC_DEFAULT_OPUS_MODEL"] = modelMappings[3]?.value ?? "";

    return JSON.stringify({ env }, null, 2);
  }, [
    claudeMode,
    modelMappings,
    selectedChannelId,
    channels,
    channelBaseUrl,
    proxyKey,
    proxyPort,
  ]);

  const ALL_AGENTS: AgentType[] = ["ClaudeCode", "Codex"];

  // ── Mutations ────────────────────────────────────────────────────────

  const applyProxyConfigMutation = useMutation({
    mutationFn: () =>
      applyProxyConfig(
        modelMappings[0].value,
        modelMappings[2]?.value,
        modelMappings[3]?.value,
        modelMappings[1]?.value,
      ),
    onSuccess: (result) => {
      toast.success(t("agents.configApplied"));
      queryClient.setQueryData(queryKeys.agents.claudeConfig, result);
    },
    onError: (e) => {
      const msg = e instanceof Error ? e.message : String(e);
      toast.error(`${t("agents.configFailed")}: ${msg}`);
    },
  });

  const applyDirectConfigMutation = useMutation({
    mutationFn: () =>
      applyDirectConfig(
        selectedChannelId,
        modelMappings[0].value,
        modelMappings[2]?.value,
        modelMappings[3]?.value,
        modelMappings[1]?.value,
      ),
    onSuccess: (result) => {
      toast.success(t("agents.configApplied"));
      queryClient.setQueryData(queryKeys.agents.claudeConfig, result);
    },
    onError: (e) => {
      const msg = e instanceof Error ? e.message : String(e);
      toast.error(`${t("agents.configFailed")}: ${msg}`);
    },
  });

  const applyCodexConfigMutation = useMutation({
    mutationFn: () => {
      const aliasPayloads = modelAliases.map((a) => ({
        aliasName: a.aliasName,
        targetModel: a.targetModel,
      }));
      const selectedChannel = channels.find(
        (c) => c.id === selectedChannelId,
      );
      return applyCodexConfig(
        codexMode,
        codexModel,
        codexMode === "direct" ? selectedChannelId : undefined,
        codexMode === "direct" ? channelBaseUrl : undefined,
        codexMode === "direct"
          ? (selectedChannel?.apiKeyRef || undefined)
          : undefined,
        aliasPayloads.length > 0 ? aliasPayloads : undefined,
      );
    },
    onSuccess: (result) => {
      toast.success(result);
      // Refresh codex config after applying
      void queryClient.invalidateQueries({
        queryKey: queryKeys.agents.codexConfig,
      });
    },
    onError: (e) => {
      const msg = e instanceof Error ? e.message : String(e);
      toast.error(msg);
    },
  });

  const installDepsMutation = useMutation({
    mutationFn: downloadCliDeps,
    onSuccess: async (msg) => {
      setDepsMsg(msg);
      await queryClient.invalidateQueries({
        queryKey: queryKeys.agents.binaries,
      });
      if (selectedAgent) {
        await queryClient.invalidateQueries({
          queryKey: queryKeys.agents.envCheck(selectedAgent),
        });
      }
    },
    onError: (e) => {
      setDepsMsg(e instanceof Error ? e.message : String(e));
    },
  });

  // ── Handlers ─────────────────────────────────────────────────────────

  const handleSelectAgent = useCallback((agent: AgentType) => {
    setSelectedAgent(agent);
    setSelectedChannelId("");
  }, []);

  const handleCheckAll = useCallback(async () => {
    setChecking(true);
    await Promise.all(envCheckQueries.map((q) => q.refetch()));
    setChecking(false);
  }, [envCheckQueries]);

  const handleInstallDeps = useCallback(async () => {
    setDepsInstalling(true);
    setDepsMsg("");
    try {
      await installDepsMutation.mutateAsync();
    } finally {
      setDepsInstalling(false);
    }
  }, [installDepsMutation]);

  const selectedChannel = channels.find((c) => c.id === selectedChannelId);
  const check = selectedAgent ? envChecks[selectedAgent] : null;

  return (
    <div className="space-y-4">
      {/* Top bar: Agent Tabs + Actions */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-1.5 flex-wrap">
          {ALL_AGENTS.map((agent) => {
            const isSelected = selectedAgent === agent;
            const cfg = configs.find(
              (x) => x.agentType === agent && x.hooksInstalled,
            );
            const binaryInstalled = agentBinaries[agent];
            return (
              <Button
                key={agent}
                variant={isSelected ? "default" : "outline"}
                size="xs"
                onClick={() => handleSelectAgent(agent)}
              >
                {t(`agents.types.${agent}`)}
                {cfg && (
                  <CheckCircle2 className="inline size-3 ml-1 text-emerald-400" />
                )}
                {!cfg && binaryInstalled && (
                  <span className="inline-block size-2 ml-1 rounded-full bg-emerald-500" />
                )}
              </Button>
            );
          })}
        </div>
        <Button
          variant="default"
          size="xs"
          onClick={handleCheckAll}
          disabled={checking}
        >
          <RefreshCw
            className={`size-3.5 ${checking ? "animate-spin" : ""}`}
          />
          {checking ? t("agents.checking") : t("agents.checkAll")}
        </Button>
      </div>

      {/* Body: Left (Config) + Right (Env Check) */}
      {isLoading ? (
        <div className="flex items-center justify-center py-16">
          <Spinner />
        </div>
      ) : !selectedAgent ? (
        <EmptyState icon={Settings2} title={t("agents.noConfigs")} />
      ) : (
        <div className="grid gap-4 lg:grid-cols-2">
          {/* Left: Configuration */}
          <div className="space-y-4">
            {/* Claude Config (ClaudeCode only) */}
            {selectedAgent === "ClaudeCode" && (
              <Card>
                <CardContent className="space-y-4">
                  <p className="text-xs font-semibold text-foreground flex items-center gap-1.5">
                    <Key className="size-3.5" />
                    {t("agents.claudeConfig")}
                  </p>

                  {/* Mode Toggle Card */}
                  <div className="rounded-lg bg-muted p-3 space-y-3">
                    <div className="flex items-center justify-between gap-3">
                      <div className="min-w-0">
                        <p className="text-xs font-medium text-foreground">
                          {claudeMode === "proxy"
                            ? t("agents.proxyMode")
                            : t("agents.directMode")}
                        </p>
                        <p className="text-xs text-muted-foreground mt-0.5">
                          {claudeMode === "proxy"
                            ? "Claude Code → 本地代理 → 自动选最优渠道"
                            : "Claude Code → 直连上游渠道"}
                        </p>
                      </div>
                      <Switch
                        checked={claudeMode === "direct"}
                        onCheckedChange={(checked) => {
                          setClaudeMode(checked ? "direct" : "proxy");
                          setSelectedChannelId("");
                          setModelMappings([
                            { label: "主模型", value: "claude-sonnet-4-6" },
                            { label: "Haiku", value: "claude-haiku-4-5" },
                            { label: "Sonnet", value: "claude-sonnet-4-6" },
                            { label: "Opus", value: "claude-opus-4-7" },
                          ]);
                        }}
                      />
                    </div>

                    {/* Proxy Form */}
                    {claudeMode === "proxy" && (
                      <div className="space-y-2 pt-1 border-t border-border/50">
                        {claudeConfig?.mode === "proxy" && (
                          <div className="grid grid-cols-2 gap-2 text-xs text-muted-foreground">
                            <div className="flex items-center gap-1">
                              <span className="text-muted-foreground/70">
                                {t("agents.currentPort")}:
                              </span>
                              <span className="font-mono text-muted-foreground">
                                {proxyPort}
                              </span>
                            </div>
                            <div className="flex items-center gap-1">
                              <span className="text-muted-foreground/70">
                                {t("agents.currentToken")}:
                              </span>
                              <span className="font-mono text-muted-foreground truncate">
                                {maskToken(
                                  claudeConfig.env["ANTHROPIC_AUTH_TOKEN"],
                                )}
                              </span>
                            </div>
                          </div>
                        )}
                        <Button
                          variant="default"
                          size="xs"
                          className="w-full"
                          onClick={() =>
                            void applyProxyConfigMutation.mutateAsync()
                          }
                          disabled={applyProxyConfigMutation.isPending}
                        >
                          {t("agents.applyConfig")}
                        </Button>
                      </div>
                    )}

                    {/* Direct Form */}
                    {claudeMode === "direct" && (
                      <div className="space-y-2 pt-1 border-t border-border/50">
                        <label className="text-xs text-muted-foreground">
                          {t("agents.selectChannel")}
                        </label>
                        <Select
                          value={selectedChannelId}
                          onValueChange={setSelectedChannelId}
                        >
                          <SelectTrigger className="w-full h-7 text-xs">
                            <SelectValue
                              placeholder={t("agents.selectChannel")}
                            />
                          </SelectTrigger>
                          <SelectContent>
                            {directModeChannels.map((ch) => (
                              <SelectItem key={ch.id} value={ch.id}>
                                {ch.name} ({ch.healthStatus})
                              </SelectItem>
                            ))}
                          </SelectContent>
                        </Select>
                        {selectedChannel && (
                          <div className="text-xs text-muted-foreground space-y-1">
                            <div className="flex items-center gap-1">
                              <span className="text-muted-foreground/70">URL:</span>
                              <span className="font-mono text-muted-foreground truncate">
                                {channelBaseUrl}
                              </span>
                            </div>
                          </div>
                        )}
                        <Button
                          variant="default"
                          size="xs"
                          className="w-full"
                          onClick={() =>
                            void applyDirectConfigMutation.mutateAsync()
                          }
                          disabled={
                            !selectedChannelId ||
                            applyDirectConfigMutation.isPending
                          }
                        >
                          {t("agents.applyConfig")}
                        </Button>
                      </div>
                    )}
                  </div>
                </CardContent>
              </Card>
            )}

            {/* Model Mapping Section */}
            {selectedAgent === "ClaudeCode" && (
              <Card>
                <CardContent className="space-y-3">
                  <p className="text-xs font-semibold text-foreground flex items-center gap-1.5">
                    <ArrowRightLeft className="size-3.5" />
                    模型映射
                  </p>
                  <div className="space-y-2.5">
                    {modelMappings.map((mapping, i) => (
                      <div key={i} className="space-y-1">
                        <label className="text-xs text-muted-foreground">
                          {mapping.label}
                        </label>
                        <ModelPicker
                          value={mapping.value}
                          onChange={(v) => {
                            const next = [...modelMappings];
                            next[i] = { ...next[i], value: v };
                            setModelMappings(next);
                          }}
                          providers={providers}
                          models={models}
                          availableModels={availableModels}
                        />
                      </div>
                    ))}
                  </div>
                </CardContent>
              </Card>
            )}

            {/* JSON Config Section */}
            {selectedAgent === "ClaudeCode" &&
              (claudeConfig ?? displayContent) && (
                <Card>
                  <CardContent className="space-y-3">
                    <p className="text-xs font-semibold text-foreground flex items-center gap-1.5">
                      <Code2 className="size-3.5" />
                      配置 JSON
                    </p>
                    <pre className="rounded-lg border border-border bg-background p-3 text-xs font-mono text-muted-foreground overflow-x-auto max-h-96 overflow-y-auto whitespace-pre-wrap break-all">
                      {maskJsonContent(displayContent)}
                    </pre>
                  </CardContent>
                </Card>
              )}

            {/* ── Codex Config (shown when Codex agent is selected) ────── */}
            {selectedAgent === "Codex" && (
              <Card>
                <CardContent className="space-y-3">
                  <p className="text-xs font-semibold text-foreground flex items-center gap-1.5">
                    <Key className="size-3.5" />
                    Codex 配置
                  </p>

                  {codexAuthKeyStatus === "out_of_sync" && (
                    <div className="rounded-lg border border-amber-800 bg-amber-900/20 px-3 py-2 text-xs text-amber-400 flex items-start gap-2">
                      <AlertTriangle className="size-4 flex-shrink-0 mt-0.5" />
                      <div>
                        <p className="font-medium">密钥不同步</p>
                        <p className="text-amber-400/80 mt-0.5">
                          Codex
                          的认证密钥与本地代理不一致，可能导致 401
                          错误。请点击"应用配置"重新同步。
                        </p>
                      </div>
                    </div>
                  )}

                  <div className="rounded-lg bg-muted p-3 space-y-3">
                    <div className="flex items-center justify-between gap-3">
                      <div className="min-w-0">
                        <p className="text-xs font-medium text-foreground">
                          {codexMode === "proxy" ? "代理模式" : "直连模式"}
                        </p>
                        <p className="text-xs text-muted-foreground mt-0.5">
                          {codexMode === "proxy"
                            ? "Codex → 本地代理 → 自动选最优渠道"
                            : "Codex → 直连上游渠道"}
                        </p>
                      </div>
                      <Switch
                        checked={codexMode === "direct"}
                        onCheckedChange={(checked) => {
                          setCodexMode(checked ? "direct" : "proxy");
                          setSelectedChannelId("");
                        }}
                      />
                    </div>

                    {/* Proxy Mode */}
                    {codexMode === "proxy" && (
                      <div className="space-y-2 pt-1 border-t border-border/50">
                        <p className="text-xs text-muted-foreground">
                          代理地址: http://127.0.0.1:{proxyPort}
                        </p>
                      </div>
                    )}

                    {/* Model Selector */}
                    <div className="space-y-2 pt-1 border-t border-border/50">
                      <label className="text-xs text-muted-foreground">模型</label>
                      <Select
                        value={codexModel}
                        onValueChange={setCodexModel}
                      >
                        <SelectTrigger className="w-full h-7 text-xs">
                          <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                          {modelAliases
                            .filter((a) => a.targetModel)
                            .map((a) => (
                              <SelectItem
                                key={a.aliasName}
                                value={a.aliasName}
                              >
                                {a.aliasName}
                              </SelectItem>
                            ))}
                          {modelAliases.filter((a) => a.targetModel)
                            .length === 0 && (
                            <SelectItem value={codexModel}>
                              {codexModel}
                            </SelectItem>
                          )}
                        </SelectContent>
                      </Select>
                      <p className="text-xs text-muted-foreground">
                        默认 {codexModel} · 支持 5 个官方模型
                      </p>
                    </div>

                    {/* Direct Mode */}
                    {codexMode === "direct" && (
                      <div className="space-y-2 pt-1 border-t border-border/50">
                        <label className="text-xs text-muted-foreground">
                          渠道
                        </label>
                        <Select
                          value={selectedChannelId}
                          onValueChange={setSelectedChannelId}
                        >
                          <SelectTrigger className="w-full h-7 text-xs">
                            <SelectValue placeholder="选择渠道..." />
                          </SelectTrigger>
                          <SelectContent>
                            {directModeChannels.map((ch) => (
                              <SelectItem key={ch.id} value={ch.id}>
                                {ch.name}
                              </SelectItem>
                            ))}
                          </SelectContent>
                        </Select>
                        {selectedChannel && (
                          <div className="text-xs text-muted-foreground space-y-1">
                            <div className="flex items-center gap-1">
                              <span className="text-muted-foreground/70">URL:</span>
                              <span className="font-mono text-muted-foreground truncate">
                                {channelBaseUrl || "(空)"}
                              </span>
                            </div>
                            <div className="flex items-center gap-1">
                              <span className="text-muted-foreground/70">协议:</span>
                              <span className="font-mono text-muted-foreground">
                                {agentProtocol}
                              </span>
                            </div>
                          </div>
                        )}
                      </div>
                    )}
                  </div>

                  {/* Apply Button */}
                  <Button
                    variant="default"
                    size="xs"
                    className="w-full"
                    onClick={() =>
                      void applyCodexConfigMutation.mutateAsync()
                    }
                    disabled={
                      (codexMode === "direct" && !selectedChannelId) ||
                      applyCodexConfigMutation.isPending
                    }
                  >
                    应用配置
                  </Button>
                </CardContent>
              </Card>
            )}

            {/* ── Model Alias Management (Codex proxy mode only) ────── */}
            {selectedAgent === "Codex" && codexMode === "proxy" && (
              <Card>
                <CardContent className="space-y-3">
                  <p className="text-xs font-semibold text-foreground flex items-center gap-1.5">
                    模型别名映射
                  </p>

                  {modelAliases.length === 0 ? (
                    <p className="text-xs text-muted-foreground text-center py-4">
                      暂无映射
                    </p>
                  ) : (
                    <div className="space-y-2">
                      {modelAliases.map((a, i) => (
                        <div
                          key={a.aliasName}
                          className="flex items-center gap-2"
                        >
                          <span
                            className="font-mono text-xs text-foreground w-28 shrink-0 truncate"
                            title={a.aliasName}
                          >
                            {a.aliasName}
                          </span>
                          <span className="text-muted-foreground text-xs">→</span>
                          <div className="flex-1">
                            <ModelPicker
                              value={a.targetModel}
                              onChange={(v) => {
                                const next = [...modelAliases];
                                next[i] = { ...next[i], targetModel: v };
                                queryClient.setQueryData(
                                  queryKeys.agents.modelAliases,
                                  next,
                                );
                              }}
                              providers={providers}
                              models={models}
                              availableModels={availableModels}
                            />
                          </div>
                        </div>
                      ))}
                    </div>
                  )}

                  <p className="text-xs text-muted-foreground">
                    {modelAliases.filter((a) => a.targetModel).length}/
                    {modelAliases.length} 条已设置 · 点击「应用配置」保存
                  </p>
                </CardContent>
              </Card>
            )}
          </div>

          {/* Right: Environment Check */}
          <Card>
            <CardContent className="space-y-4">
              <p className="text-xs font-medium text-muted-foreground flex items-center gap-2">
                {t("agents.envSummary")}
                {check && <StatusBadge status={check.status} />}
              </p>

              {!check ? (
                <div className="flex items-center justify-center py-12">
                  <Spinner />
                </div>
              ) : (
                <>
                  {/* Summary Grid */}
                  <div className="grid grid-cols-2 gap-2">
                    <Card>
                      <CardContent className="p-3">
                        <p className="text-xs text-muted-foreground">
                          {t("agents.binary")}
                        </p>
                        <p className="mt-1 text-lg font-semibold tabular-nums">
                          {check.binary.filter((b) => b.installed).length}
                          <span className="text-xs font-normal text-muted-foreground">
                            /{check.binary.length}
                          </span>
                        </p>
                      </CardContent>
                    </Card>
                    <Card>
                      <CardContent className="p-3">
                        <p className="text-xs text-muted-foreground">
                          {t("agents.permission")}
                        </p>
                        <p className="mt-1 text-lg font-semibold tabular-nums">
                          {check.permission.filter((p) => p.granted).length}
                          <span className="text-xs font-normal text-muted-foreground">
                            /{check.permission.length}
                          </span>
                        </p>
                      </CardContent>
                    </Card>
                    <Card>
                      <CardContent className="p-3">
                        <p className="text-xs text-muted-foreground">
                          {t("agents.network")}
                        </p>
                        <p className="mt-1 text-lg font-semibold tabular-nums">
                          {check.network.filter((n) => n.reachable).length}
                          <span className="text-xs font-normal text-muted-foreground">
                            /{check.network.length}
                          </span>
                        </p>
                      </CardContent>
                    </Card>
                  </div>

                  {/* Binary Details */}
                  <DetailsSection
                    icon={Settings2}
                    title={t("agents.binaryDetails")}
                  >
                    {check.binary.map((b, i) => (
                      <div
                        key={i}
                        className="flex items-center justify-between px-3 py-2 text-xs"
                      >
                        <span className="text-foreground">{b.name}</span>
                        <span className="flex items-center gap-1">
                          {b.installed ? (
                            <>
                              <CheckCircle2 className="size-3 text-emerald-400" />
                              <span className="text-emerald-400">
                                {b.version ?? ""}
                              </span>
                            </>
                          ) : (
                            <>
                              <XCircle className="size-3 text-red-400" />
                              <span className="text-red-400">
                                {t("agents.notInstalled")}
                              </span>
                            </>
                          )}
                        </span>
                      </div>
                    ))}
                    {check.binary.some((b) => !b.installed) && (
                      <div className="px-3 py-2">
                        {depsMsg && (
                          <p className="text-xs text-muted-foreground mb-2">
                            {depsMsg}
                          </p>
                        )}
                        <Button
                          variant="default"
                          size="xs"
                          className="w-full"
                          onClick={handleInstallDeps}
                          disabled={depsInstalling}
                        >
                          {depsInstalling
                            ? t("agents.installing")
                            : t(
                                "agents.installDeps",
                                "Install CLI Dependencies",
                              )}
                        </Button>
                      </div>
                    )}
                  </DetailsSection>

                  {/* Permissions */}
                  <DetailsSection
                    icon={ShieldCheck}
                    title={t("agents.permissions")}
                  >
                    {check.permission.map((p, i) => (
                      <div
                        key={i}
                        className="flex items-center justify-between px-3 py-2 text-xs"
                      >
                        <span className="text-foreground">{p.name}</span>
                        {p.granted ? (
                          <CheckCircle2 className="size-3 text-emerald-400" />
                        ) : (
                          <XCircle className="size-3 text-red-400" />
                        )}
                      </div>
                    ))}
                  </DetailsSection>

                  {/* Network */}
                  <DetailsSection
                    icon={Network}
                    title={t("agents.networkChecks")}
                  >
                    {check.network.map((n, i) => (
                      <div
                        key={i}
                        className="flex items-center justify-between px-3 py-2 text-xs"
                      >
                        <span
                          className="font-mono text-foreground truncate"
                          title={n.target}
                        >
                          {n.target}
                        </span>
                        <span className="flex items-center gap-1 ml-2 shrink-0">
                          {n.reachable ? (
                            <>
                              <CheckCircle2 className="size-3 text-emerald-400" />
                              {n.latencyMs != null && (
                                <span className="text-emerald-400">
                                  {n.latencyMs}ms
                                </span>
                              )}
                            </>
                          ) : (
                            <>
                              <XCircle className="size-3 text-red-400" />
                              <span className="text-red-400">
                                {t("agents.unreachable")}
                              </span>
                            </>
                          )}
                        </span>
                      </div>
                    ))}
                  </DetailsSection>

                  {/* Tokenless usage */}
                  {(() => {
                    const tl = check.binary.find(
                      (b) => b.name === "tokenless",
                    );
                    if (!tl?.installed) return null;
                    const tokenlessAgent = selectedAgent
                      ? (TOKENLESS_AGENT[selectedAgent] ?? "claude")
                      : "claude";
                    const hookMode = isHookAgent(selectedAgent);
                    return (
                      <DetailsSection
                        icon={Terminal}
                        title={t("agents.tokenlessUsage")}
                      >
                        <div className="space-y-2 px-3 py-2">
                          {hookMode ? (
                            <>
                              <p className="text-xs text-muted-foreground">
                                {t("agents.tokenlessInitDesc")}
                              </p>
                              <div className="rounded-md bg-background border border-border px-3 py-2">
                                <code className="text-xs text-emerald-400 font-mono select-all">
                                  tokenless init --agent {tokenlessAgent}
                                </code>
                              </div>
                              <div className="rounded-md bg-background border border-border px-3 py-2">
                                <code className="text-xs text-amber-400 font-mono select-all">
                                  tokenless init --agent {tokenlessAgent}{" "}
                                  --passthrough
                                </code>
                              </div>
                              <p className="text-xs text-amber-500">
                                {t("agents.tokenlessPassthrough")}
                              </p>
                              <div className="rounded-md bg-background border border-border px-3 py-2">
                                <code className="text-xs text-muted-foreground font-mono select-all">
                                  tokenless init --agent {tokenlessAgent}{" "}
                                  --no-compress
                                </code>
                              </div>
                              <p className="text-xs text-muted-foreground">
                                {t("agents.tokenlessNoCompress")}
                              </p>
                            </>
                          ) : (
                            <>
                              <p className="text-xs text-muted-foreground">
                                {t("agents.tokenlessCodexDesc")}
                              </p>
                              <div className="rounded-md bg-background border border-border px-3 py-2">
                                <code className="text-xs text-emerald-400 font-mono select-all">
                                  tokenless init --agent {tokenlessAgent}
                                </code>
                              </div>
                              <div className="rounded-md bg-background border border-border px-3 py-2">
                                <code className="text-xs text-blue-400 font-mono select-all">
                                  tokenless init -g --agent{" "}
                                  {tokenlessAgent}
                                </code>
                              </div>
                              <p className="text-xs text-amber-500">
                                {t("agents.tokenlessNotApplicable")}
                              </p>
                            </>
                          )}
                        </div>
                      </DetailsSection>
                    );
                  })()}
                </>
              )}
            </CardContent>
          </Card>
        </div>
      )}

      {/* ── Dev Tools Section ──────────────────────────── */}
      <div className="rounded-xl border border-border bg-card/40 p-4 space-y-3">
        <h3 className="text-sm font-semibold text-foreground flex items-center gap-2">
          {t("tools.devTools", "Dev Tools")}
        </h3>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <ToolVersionCard tool="tokenless" />
          <ToolVersionCard tool="rtk" />
        </div>
      </div>
    </div>
  );
}

/** Collapsible detail section for env check items */
function DetailsSection({
  icon: Icon,
  title,
  children,
}: {
  icon: React.ComponentType<{ className?: string }>;
  title: string;
  children: React.ReactNode;
}): React.JSX.Element {
  const [open, setOpen] = useState(false);
  return (
    <div>
      <Button
        variant="ghost"
        size="xs"
        onClick={() => setOpen(!open)}
        className="w-full justify-start gap-1 text-xs font-medium"
      >
        <Icon className="size-3" />
        {title}
      </Button>
      {open && (
        <div className="mt-1 rounded-lg border border-border bg-card/80 divide-y divide-border">
          {children}
        </div>
      )}
    </div>
  );
}
