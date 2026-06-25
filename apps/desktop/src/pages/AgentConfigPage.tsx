import { useTranslation } from "react-i18next";
import { useEffect, useState, useCallback, useMemo } from "react";
import {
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
} from "lucide-react";
import { ACTIVE_AGENTS, listAgentConfigs, checkEnvironment, checkAgentBinaries, getClaudeCurrentSettings, applyProxyConfig, applyDirectConfig, listChannels, listChannelModels, listModels, downloadCliDeps, loadAgentConfig, applyCodexConfig, listModelAliases, getProxyStatus, getCodexConfig } from "../invoke";
import type { AgentConfigSummary, EnvCheckResult, AgentType, ClaudeConfigResponse, Channel, ChannelModelBinding, ModelAlias, AuthKeyStatus } from "../invoke";
import ToolVersionCard from "../components/ToolVersionCard";

function maskToken(token: string | undefined): string {
  if (!token) return "--";
  if (token.length <= 8) return token;
  return token.slice(0, 8) + "***";
}

function maskJsonContent(json: string): string {
  return json.replace(/"ANTHROPIC_AUTH_TOKEN"\s*:\s*"[^"]*"/g, '"ANTHROPIC_AUTH_TOKEN": "[REDACTED]"');
}

function StatusBadge({ status }: { status: string }): React.JSX.Element {
  const { t } = useTranslation();
  const config = {
    Ready: {
      icon: CheckCircle2,
      color: "text-emerald-400",
      bg: "bg-emerald-400/10",
      border: "border-emerald-400/20",
      label: t("agents.statusReady"),
    },
    Partial: {
      icon: AlertTriangle,
      color: "text-amber-400",
      bg: "bg-amber-400/10",
      border: "border-amber-400/20",
      label: t("agents.statusPartial"),
    },
    NotReady: {
      icon: XCircle,
      color: "text-red-400",
      bg: "bg-red-400/10",
      border: "border-red-400/20",
      label: t("agents.statusNotReady"),
    },
  }[status] ?? {
    icon: AlertTriangle,
    color: "text-slate-400",
    bg: "bg-slate-400/10",
    border: "border-slate-400/20",
    label: status,
  };

  const Icon = config.icon;

  return (
    <span
      className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs ${config.border} ${config.bg} ${config.color}`}
    >
      <Icon className="h-3 w-3" />
      {config.label}
    </span>
  );
}

export default function AgentConfigPage(): React.JSX.Element {
  const { t } = useTranslation();
  const [configs, setConfigs] = useState<AgentConfigSummary[]>([]);
  const [envChecks, setEnvChecks] = useState<Record<string, EnvCheckResult>>({});
  const [agentBinaries, setAgentBinaries] = useState<Record<string, boolean>>({});
  const [loading, setLoading] = useState(true);
  const [checking, setChecking] = useState(false);
  const [selectedAgent, setSelectedAgent] = useState<AgentType | null>(null);
  // Claude config state
  const [claudeConfig, setClaudeConfig] = useState<ClaudeConfigResponse | null>(null);
  const [claudeMode, setClaudeMode] = useState<"proxy" | "direct">("proxy");
  const [applyStatus, setApplyStatus] = useState<{ type: "success" | "error" | null; message: string }>({ type: null, message: "" });

  // Codex config state
  const [codexMode, setCodexMode] = useState<"proxy" | "direct">("proxy");
  const [codexAuthKeyStatus, setCodexAuthKeyStatus] = useState<AuthKeyStatus>("not_configured");

  // Model alias state
  const [aliases, setAliases] = useState<ModelAlias[]>([]);

  // Channel & model state (from Admin API)
  const [channels, setChannels] = useState<Channel[]>([]);
  const [channelModels, setChannelModels] = useState<ChannelModelBinding[]>([]);
  const [selectedChannelId, setSelectedChannelId] = useState("");
  const [allModelNames, setAllModelNames] = useState<string[]>([]);
  const [depsInstalling, setDepsInstalling] = useState(false);
  const [depsMsg, setDepsMsg] = useState("");

  // Model mapping state (ClaudeCode / hook-based agents)
  const [availableModels, setAvailableModels] = useState<string[]>([]);
  const [modelMappings, setModelMappings] = useState([
    { label: "主模型", value: "claude-sonnet-4-6" },
    { label: "Haiku", value: "claude-haiku-4-5" },
    { label: "Sonnet", value: "claude-sonnet-4-6" },
    { label: "Opus", value: "claude-opus-4-7" },
  ]);

  // Codex model selection (independent from ClaudeCode modelMappings)
  const [codexModel, setCodexModel] = useState("gpt-5.5");

  const selectedChannel = channels.find((c) => c.id === selectedChannelId);

  /** Agent type → tokenless `--agent` argument name */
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

  /** Whether the agent uses hooks (vs rules-only like Codex). */
  const isHookAgent = (agent: AgentType | null): boolean => {
    if (!agent) return true;
    return agent !== "Codex";
  };

  /** Protocol each agent type needs for direct-mode channel routing. */
  const AGENT_PROTOCOL: Partial<Record<AgentType, string>> = {
    ClaudeCode: "anthropic_messages",
    Codex: "openai_responses",
  };

  /** Lower-case protocol name the current agent requires. */
  const agentProtocol = selectedAgent ? (AGENT_PROTOCOL[selectedAgent] ?? "") : "";

  /** Extract baseUrl from protocols JSON for the current agentProtocol. */
  const channelBaseUrl = useMemo(() => {
    if (!selectedChannel?.protocols) return selectedChannel?.baseUrl ?? "";
    try {
      const arr = JSON.parse(selectedChannel.protocols) as Array<{ protocol?: string; baseUrl?: string }>;
      const match = arr.find((p) => p.protocol === agentProtocol) ?? arr[0];
      return match?.baseUrl || selectedChannel.baseUrl || "";
    } catch { return selectedChannel.baseUrl || ""; }
  }, [selectedChannel, agentProtocol]);

  // ── Protocol-aware helpers ──────────────────────────────────────────────

  /** Returns `true` when the channel-level `protocols` JSON string
   *  (or single `protocol` value) includes the agent's required protocol.
   *  Empty / null / missing → does NOT support. */
  const channelSupportsProtocol = (protocols: string | undefined): boolean => {
    if (!protocols || !agentProtocol) return false;
    return protocols.includes(agentProtocol);
  };

  /** Returns `true` when the binding-level `protocols` JSON string supports
   *  the agent's required protocol.
   *
   *  Binding protocols field from proxy:
   *  - `"[]"` (empty)  → inherits ALL channel protocols → compatible
   *  - `"[\"openai_chat\"]"` → only openai_chat → check if matches
   *  - null/undefined → treat as compatible (conservative fallback)
   */
  const bindingSupportsProtocol = (protocols: string): boolean => {
    if (!agentProtocol) return true;
    if (!protocols || protocols === "[]" || protocols === "null") return true; // inherits channel
    return protocols.includes(agentProtocol);
  };

  // ── Direct-mode filtered views (proxy mode shows everything) ────────────

  /** Channels that support the current agent's required protocol. */
  const directModeChannels = useMemo(
    () => channels.filter((c) => channelSupportsProtocol(c.protocols || c.protocol)),
    [channels, agentProtocol],
  );

  /** Channel IDs that support the current agent's protocol. */
  const protocolChannelIds = useMemo(
    () => new Set(directModeChannels.map((c) => c.id)),
    [directModeChannels],
  );

  /** Model names from bindings of protocol-compatible channels. */
  const protocolModelNames = useMemo(
    () =>
      new Set(
        channelModels
          .filter(
            (b) =>
              protocolChannelIds.has(b.channelId) &&
              bindingSupportsProtocol(b.protocols),
          )
          .map((b) => b.upstreamName),
      ),
    [channelModels, protocolChannelIds, agentProtocol],
  );

  /** Model names filtered for direct mode (only protocol-compatible). */
  const directModeModelNames = useMemo(
    () => allModelNames.filter((n) => protocolModelNames.has(n)),
    [allModelNames, protocolModelNames],
  );

  const [proxyKey, setProxyKey] = useState<string>("");
  const [proxyPort, setProxyPort] = useState<number>(11837);

  // Fetch the real proxy x-api-key and port for display and auto-fill
  useEffect(() => {
    getProxyStatus().then((s) => {
      setProxyKey(s.proxyKey ?? "");
      if (s.port) setProxyPort(s.port);
    }).catch(() => {});
  }, []);

  const displayContent = useMemo(() => {
    const env: Record<string, string> = {};

    if (claudeMode === "proxy") {
      env["ANTHROPIC_BASE_URL"] = `http://127.0.0.1:${proxyPort}`;
      env["ANTHROPIC_AUTH_TOKEN"] = proxyKey || "(代理未启动)";
    } else {
      env["ANTHROPIC_BASE_URL"] = selectedChannel ? channelBaseUrl : "(请选择渠道)";
      env["ANTHROPIC_AUTH_TOKEN"] = selectedChannel ? `(渠道: ${selectedChannel.name})` : "(请选择渠道)";
    }
    env["ANTHROPIC_MODEL"] = modelMappings[0]?.value ?? "";
    env["ANTHROPIC_DEFAULT_HAIKU_MODEL"] = modelMappings[1]?.value ?? "";
    env["ANTHROPIC_DEFAULT_SONNET_MODEL"] = modelMappings[2]?.value ?? "";
    env["ANTHROPIC_DEFAULT_OPUS_MODEL"] = modelMappings[3]?.value ?? "";

    return JSON.stringify({ env }, null, 2);
  }, [claudeMode, modelMappings, selectedChannel, channelBaseUrl, proxyKey, proxyPort]);

  const ALL_AGENTS: AgentType[] = ["ClaudeCode", "Codex"];

  // Initialize: only check the initial agent, then background-check the rest
  useEffect(() => {
    const init = async (): Promise<void> => {
      setLoading(true);
      let cfgList: AgentConfigSummary[] = [];
      try {
        cfgList = await listAgentConfigs();
        setConfigs(cfgList);
      } catch (e: unknown) {
        console.error("[AgentConfig] list_agent_configs failed:", e);
      }

      // Auto-select first agent with hooks installed, or fallback to ClaudeCode
      const installed = cfgList.filter((x) => x.hooksInstalled);
      const first = installed.length > 0 ? installed[0].agentType as AgentType : "ClaudeCode";
      setSelectedAgent(first);
      loadClaudeConfig(first);
      // Load model aliases and model list if initial agent is Codex
      if (first === "Codex") {
        listModelAliases().then(setAliases).catch(() => {});
        loadCodexConfig();
        Promise.all([
          listChannels().then((chs) => setChannels(chs.filter((c) => c.enabled && c.healthStatus === "Healthy"))),
          listChannelModels().then((binds) => setChannelModels(binds)),
          listModels(undefined, true).then((models) => {
            const names = models.map((m) => m.clientName).sort();
            setAllModelNames(names);
          }),
        ]).catch(() => {});
      }

      // Check the initial agent
      const results: Record<string, EnvCheckResult> = {};
      try {
        results[first] = await checkEnvironment(first);
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : String(e);
        console.warn(`[AgentConfig] check_environment(${first}) failed:`, msg);
      }
      setEnvChecks(results);
      setLoading(false);

      // Background-check remaining agents (non-blocking)
      const bgTypes: AgentType[] = ACTIVE_AGENTS.filter((a) => a !== first);
      for (const agent of bgTypes) {
        checkEnvironment(agent)
          .then((r) => setEnvChecks((prev) => ({ ...prev, [agent]: r })))
          .catch((e: unknown) => {
            const msg = e instanceof Error ? e.message : String(e);
            console.warn(`[AgentConfig] bg check ${agent} failed:`, msg);
          });
      }
      // Background-check which agent CLI binaries are installed
      checkAgentBinaries()
        .then((results) => {
          const map: Record<string, boolean> = {};
          for (const [agent, installed] of results) {
            map[agent] = installed;
          }
          setAgentBinaries(map);
        })
        .catch((e: unknown) => {
          const msg = e instanceof Error ? e.message : String(e);
          console.warn("[AgentConfig] check_agent_binaries failed:", msg);
        });
    };
    void init();
  }, []);

  const loadClaudeConfig = (agent: AgentType): void => {
    if (agent === "ClaudeCode") {
      getClaudeCurrentSettings()
        .then((cfg) => {
          setClaudeConfig(cfg);
          setClaudeMode(cfg.mode === "direct" ? "direct" : "proxy");
        })
        .catch(() => {});
      // Restore persisted selections (channel, model mappings) from DB
      loadAgentConfig(agent).then((saved) => {
        if (saved.channelId) setSelectedChannelId(saved.channelId);
        if (saved.model) setModelMappings((prev) => {
          const next = [...prev];
          next[0] = { ...next[0], value: saved.model! };
          return next;
        });
        if (saved.haikuModel) setModelMappings((prev) => {
          const next = [...prev];
          next[1] = { ...next[1], value: saved.haikuModel! };
          return next;
        });
        if (saved.sonnetModel) setModelMappings((prev) => {
          const next = [...prev];
          next[2] = { ...next[2], value: saved.sonnetModel! };
          return next;
        });
        if (saved.opusModel) setModelMappings((prev) => {
          const next = [...prev];
          next[3] = { ...next[3], value: saved.opusModel! };
          return next;
        });
      }).catch(() => {});
      // Fetch channels + available models + bindings (unfiltered)
      Promise.all([
        listChannels().then((chs) => setChannels(chs.filter((c) => c.enabled && c.healthStatus === "Healthy"))),
        listChannelModels().then((binds) => setChannelModels(binds)),
        listModels(undefined, true).then((models) => {
          const names = models.map((m) => m.clientName).sort();
          setAllModelNames(names);
          setAvailableModels(names);
        }),
      ]).catch(() => {});
    }
  };

  const loadCodexConfig = (): void => {
    getCodexConfig()
      .then((cfg) => {
        setCodexAuthKeyStatus(cfg.authKeyStatus);
        if (cfg.model) setCodexModel(cfg.model);
      })
      .catch(() => {});
  };

  // Filter available models (proxy: all; direct: only anthropic_messages compatible)
  useEffect(() => {
    if (claudeMode === "proxy") {
      setAvailableModels(allModelNames);
      return;
    }
    // Direct mode: filter by selected channel (all its bindings are anthropic-compatible
    // because the channel was already filtered to only anthropic-capable ones).
    if (!selectedChannelId) {
      setAvailableModels(directModeModelNames);
      return;
    }
    const channelModelNames = channelModels
      .filter(
        (b) =>
          b.channelId === selectedChannelId &&
          bindingSupportsProtocol(b.protocols),
      )
      .map((b) => b.upstreamName)
      .filter(Boolean);
    setAvailableModels(channelModelNames.length > 0 ? channelModelNames.sort() : []);
  }, [selectedChannelId, channelModels, allModelNames, claudeMode, directModeModelNames]);

  // Filter available models for Codex (proxy: all; direct: only openai_responses compatible)
  useEffect(() => {
    if (selectedAgent !== "Codex") return;
    if (codexMode === "proxy") {
      setAvailableModels(allModelNames);
      return;
    }
    // Direct mode: only models that support openai_responses
    if (!selectedChannelId) {
      setAvailableModels(directModeModelNames);
      return;
    }
    const channelModelNames = channelModels
      .filter(
        (b) =>
          b.channelId === selectedChannelId &&
          bindingSupportsProtocol(b.protocols),
      )
      .map((b) => b.upstreamName)
      .filter(Boolean);
    setAvailableModels(channelModelNames.length > 0 ? channelModelNames.sort() : []);
  }, [selectedChannelId, channelModels, allModelNames, codexMode, directModeModelNames, selectedAgent]);

  // Load model aliases on mount (removed — loaded per-agent in handleSelectAgent)

  const handleCheckAll = useCallback(async () => {
    setChecking(true);
    const results: Record<string, EnvCheckResult> = { ...envChecks };
    const types = [...ACTIVE_AGENTS];
    for (const agent of types) {
      if (results[agent]) continue; // skip already-checked agents
      try {
        results[agent] = await checkEnvironment(agent);
      } catch (e: unknown) {
        const msg = e instanceof Error ? e.message : String(e);
        console.warn(`[AgentConfig] check_environment(${agent}) failed:`, msg);
      }
    }
    setEnvChecks(results);
    setChecking(false);
  }, [envChecks]);

  const handleSelectAgent = (agent: AgentType): void => {
    setSelectedAgent(agent);
    setSelectedChannelId("");
    setApplyStatus({ type: null, message: "" });
    loadClaudeConfig(agent);
    // Load model aliases and channel/model list for Codex dropdowns
    if (agent === "Codex") {
      listModelAliases().then((as) => { setAliases(as); if (as.length > 0) setCodexModel(as[0].aliasName); }).catch(() => {});
      // Also load channels + models for alias target dropdown
      Promise.all([
        listChannels().then((chs) => setChannels(chs.filter((c) => c.enabled && c.healthStatus === "Healthy"))),
        listChannelModels().then((binds) => setChannelModels(binds)),
        listModels(undefined, true).then((models) => {
          const names = models.map((m) => m.clientName).sort();
          setAllModelNames(names);
          // useEffect will filter by protocol for direct mode
        }),
      ]).catch(() => {});
    }
  };

  const handleInstallDeps = async (): Promise<void> => {
    setDepsInstalling(true);
    setDepsMsg("");
    try {
      const msg = await downloadCliDeps();
      setDepsMsg(msg);
      // Refresh binary checks
      const results = await checkAgentBinaries();
      const map: Record<string, boolean> = {};
      for (const [agent, installed] of results) map[agent] = installed;
      setAgentBinaries(map);
      // Also refresh env check
      if (selectedAgent) {
        try {
          const r = await checkEnvironment(selectedAgent);
          setEnvChecks(prev => ({ ...prev, [selectedAgent!]: r }));
        } catch { /* ignore */ }
      }
    } catch (e: unknown) {
      setDepsMsg(e instanceof Error ? e.message : String(e));
    }
    setDepsInstalling(false);
  };

  const handleApplyProxyConfig = async (): Promise<void> => {
    setApplyStatus({ type: null, message: "" });
    try {
      const result = await applyProxyConfig(
        modelMappings[0].value,
        modelMappings[2]?.value,
        modelMappings[3]?.value,
        modelMappings[1]?.value,
      );
      setClaudeConfig(result);
      setApplyStatus({ type: "success", message: t("agents.configApplied") });
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setApplyStatus({ type: "error", message: `${t("agents.configFailed")}: ${msg}` });
    }
  };

  const handleApplyDirectConfig = async (): Promise<void> => {
    if (!selectedChannelId) return;
    setApplyStatus({ type: null, message: "" });
    try {
      const result = await applyDirectConfig(
        selectedChannelId,
        modelMappings[0].value,
        modelMappings[2]?.value,
        modelMappings[3]?.value,
        modelMappings[1]?.value,
      );
      setClaudeConfig(result);
      setApplyStatus({ type: "success", message: t("agents.configApplied") });
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setApplyStatus({ type: "error", message: `${t("agents.configFailed")}: ${msg}` });
    }
  };

  const check = selectedAgent ? envChecks[selectedAgent] : null;

  return (
    <div className="space-y-4">
      {/* Top bar: Agent Tabs + Actions */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-1.5 flex-wrap">
          {ALL_AGENTS.map((agent) => {
            const isSelected = selectedAgent === agent;
            const cfg = configs.find((x) => x.agentType === agent && x.hooksInstalled);
            const binaryInstalled = agentBinaries[agent];
            return (
              <button
                key={agent}
                onClick={() => handleSelectAgent(agent)}
                className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors ${
                  isSelected
                    ? "border-brand-500 bg-brand-500/10 text-brand-400"
                    : "border-slate-700 bg-slate-900/60 text-slate-400 hover:border-slate-600 hover:text-slate-300"
                }`}
              >
                {t(`agents.types.${agent}`)}
                {cfg && (
                  <CheckCircle2 className="inline h-3 w-3 ml-1 text-emerald-400" />
                )}
                {!cfg && binaryInstalled && (
                  <span className="inline-block h-2 w-2 ml-1 rounded-full bg-emerald-500" />
                )}
              </button>
            );
          })}
        </div>
        <button
          onClick={handleCheckAll}
          disabled={checking}
          className="inline-flex items-center gap-1.5 rounded-lg bg-brand-600 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-brand-700 disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${checking ? "animate-spin" : ""}`} />
          {checking ? t("agents.checking") : t("agents.checkAll")}
        </button>
      </div>

      {/* Body: Left (Config) + Right (Env Check) */}
      {loading ? (
        <div className="flex items-center justify-center py-16">
          <RefreshCw className="h-5 w-5 animate-spin text-slate-400" />
        </div>
      ) : !selectedAgent ? (
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 py-16 text-center">
          <p className="text-sm text-slate-500">{t("agents.noConfigs")}</p>
        </div>
      ) : (
        <div className="grid gap-4 lg:grid-cols-2">
          {/* Left: Configuration */}
          <div className="space-y-4">
            {/* Claude Config (ClaudeCode only) */}
            {selectedAgent === "ClaudeCode" && (
              <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-4">
                <p className="text-xs font-semibold text-slate-300 flex items-center gap-1.5">
                  <Key className="h-3.5 w-3.5" />
                  {t("agents.claudeConfig")}
                </p>

                {applyStatus.type && (
                  <div className={`rounded-lg border px-3 py-2 text-xs ${
                    applyStatus.type === "success"
                      ? "border-emerald-800 bg-emerald-900/20 text-emerald-400"
                      : "border-red-800 bg-red-900/20 text-red-400"
                  }`}>
                    {applyStatus.message}
                  </div>
                )}

                {/* Mode Toggle Card */}
                <div className="rounded-lg border border-slate-700 bg-slate-800/40 p-3 space-y-3">
                  <div className="flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <p className="text-xs font-medium text-slate-300">
                        {claudeMode === "proxy" ? t("agents.proxyMode") : t("agents.directMode")}
                      </p>
                      <p className="text-xs text-slate-500 mt-0.5">
                        {claudeMode === "proxy"
                          ? "Claude Code → 本地代理 → 自动选最优渠道"
                          : "Claude Code → 直连上游渠道"}
                      </p>
                    </div>
                    {/* Switch-style toggle */}
                    <button
                      onClick={() => {
                        setClaudeMode(claudeMode === "proxy" ? "direct" : "proxy");
                        setSelectedChannelId("");
                        // Reset model mappings to defaults for the new mode
                        setModelMappings([
                          { label: "主模型", value: "claude-sonnet-4-6" },
                          { label: "Haiku", value: "claude-haiku-4-5" },
                          { label: "Sonnet", value: "claude-sonnet-4-6" },
                          { label: "Opus", value: "claude-opus-4-7" },
                        ]);
                      }}
                      className={`relative inline-flex h-5 w-9 shrink-0 rounded-full border-2 transition-colors ${
                        claudeMode === "direct"
                          ? "border-brand-500 bg-brand-500/20"
                          : "border-slate-600 bg-slate-700/50"
                      }`}
                    >
                      <span
                        className={`inline-block h-3.5 w-3.5 rounded-full transition-transform ${
                          claudeMode === "direct" ? "translate-x-4 bg-brand-400" : "translate-x-0.5 bg-slate-400"
                        }`}
                      />
                    </button>
                  </div>

                  {/* Proxy Form */}
                  {claudeMode === "proxy" && (
                    <div className="space-y-2 pt-1 border-t border-slate-700/50">
                      {claudeConfig?.mode === "proxy" && (
                        <div className="grid grid-cols-2 gap-2 text-xs text-slate-500">
                          <div className="flex items-center gap-1">
                            <span className="text-slate-600">{t("agents.currentPort")}:</span>
                            <span className="font-mono text-slate-400">{claudeConfig.proxyPort ?? "--"}</span>
                          </div>
                          <div className="flex items-center gap-1">
                            <span className="text-slate-600">{t("agents.currentToken")}:</span>
                            <span className="font-mono text-slate-400 truncate">{maskToken(claudeConfig.env["ANTHROPIC_AUTH_TOKEN"])}</span>
                          </div>
                        </div>
                      )}
                      <button
                        onClick={handleApplyProxyConfig}
                        className="w-full rounded-md bg-brand-600/90 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-brand-600"
                      >
                        {t("agents.applyConfig")}
                      </button>
                    </div>
                  )}

                  {/* Direct Form */}
                  {claudeMode === "direct" && (
                    <div className="space-y-2 pt-1 border-t border-slate-700/50">
                      <label className="text-xs text-slate-400">{t("agents.selectChannel")}</label>
                      <select
                        value={selectedChannelId}
                        onChange={(e) => setSelectedChannelId(e.target.value)}
                        className="w-full rounded-md border border-slate-700 bg-slate-800 px-2 py-1.5 text-xs text-slate-300 focus:border-brand-500 focus:outline-none"
                      >
                        <option value="">{t("agents.selectChannel")}</option>
                        {directModeChannels.map((ch) => (
                          <option key={ch.id} value={ch.id}>
                            {ch.name} ({ch.healthStatus})
                          </option>
                        ))}
                      </select>
                      {selectedChannel && (
                        <div className="text-xs text-slate-500 space-y-1">
                          <div className="flex items-center gap-1">
                            <span className="text-slate-600">URL:</span>
                            <span className="font-mono text-slate-400 truncate">{channelBaseUrl}</span>
                          </div>
                        </div>
                      )}
                      <button
                        onClick={handleApplyDirectConfig}
                        disabled={!selectedChannelId}
                        className="w-full rounded-md bg-brand-600/90 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-brand-600 disabled:opacity-50"
                      >
                        {t("agents.applyConfig")}
                      </button>
                    </div>
                  )}

                </div>
              </div>
            )}

            {/* Model Mapping Section */}
            {selectedAgent === "ClaudeCode" && (
              <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
                <p className="text-xs font-semibold text-slate-300 flex items-center gap-1.5">
                  <ArrowRightLeft className="h-3.5 w-3.5" />
                  模型映射
                </p>
                <div className="space-y-2.5">
                  {modelMappings.map((mapping, i) => (
                    <div key={i} className="space-y-1">
                      <label className="text-xs text-slate-400">{mapping.label}</label>
                      <select
                        value={mapping.value}
                        onChange={(e) => {
                          const next = [...modelMappings];
                          next[i] = { ...next[i], value: e.target.value };
                          setModelMappings(next);
                        }}
                        className="w-full rounded-md border border-slate-700 bg-slate-900/80 px-3 py-1.5 text-xs font-mono text-slate-300 focus:border-brand-500 focus:outline-none"
                      >
                        {availableModels.map((name) => (
                          <option key={name} value={name}>{name}</option>
                        ))}
                      </select>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {/* JSON Config Section */}
            {selectedAgent === "ClaudeCode" && (claudeConfig ?? displayContent) && (
              <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
                <p className="text-xs font-semibold text-slate-300 flex items-center gap-1.5">
                  <Code2 className="h-3.5 w-3.5" />
                  配置 JSON
                </p>
                <pre className="rounded-lg border border-slate-700 bg-slate-950 p-3 text-xs font-mono text-slate-400 overflow-x-auto max-h-96 overflow-y-auto whitespace-pre-wrap break-all">
{maskJsonContent(displayContent)}
                </pre>
              </div>
            )}

            {/* ── Codex Config (shown when Codex agent is selected) ────── */}
            {selectedAgent === "Codex" && (
              <>
                {/* Mode Toggle */}
                <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
                  <p className="text-xs font-semibold text-slate-300 flex items-center gap-1.5">
                    <Key className="h-3.5 w-3.5" />
                    Codex 配置
                  </p>

                  {codexAuthKeyStatus === "out_of_sync" && (
                    <div className="rounded-lg border border-amber-800 bg-amber-900/20 px-3 py-2 text-xs text-amber-400 flex items-start gap-2">
                      <AlertTriangle className="h-4 w-4 flex-shrink-0 mt-0.5" />
                      <div>
                        <p className="font-medium">密钥不同步</p>
                        <p className="text-amber-400/80 mt-0.5">
                          Codex 的认证密钥与本地代理不一致，可能导致 401 错误。请点击"应用配置"重新同步。
                        </p>
                      </div>
                    </div>
                  )}

                  {applyStatus.type && (
                    <div className={`rounded-lg border px-3 py-2 text-xs ${
                      applyStatus.type === "success"
                        ? "border-emerald-800 bg-emerald-900/20 text-emerald-400"
                        : "border-red-800 bg-red-900/20 text-red-400"
                    }`}>
                      {applyStatus.message}
                    </div>
                  )}

                  <div className="rounded-lg border border-slate-700 bg-slate-800/40 p-3 space-y-3">
                    <div className="flex items-center justify-between gap-3">
                      <div className="min-w-0">
                        <p className="text-xs font-medium text-slate-300">
                          {codexMode === "proxy" ? "代理模式" : "直连模式"}
                        </p>
                        <p className="text-xs text-slate-500 mt-0.5">
                          {codexMode === "proxy"
                            ? "Codex → 本地代理 → 自动选最优渠道"
                            : "Codex → 直连上游渠道"}
                        </p>
                      </div>
                      <button
                        onClick={() => {
                          setCodexMode(codexMode === "proxy" ? "direct" : "proxy");
                          setSelectedChannelId("");
                        }}
                        className={`relative inline-flex h-5 w-9 shrink-0 rounded-full border-2 transition-colors ${
                          codexMode === "direct"
                            ? "border-brand-500 bg-brand-500/20"
                            : "border-slate-600 bg-slate-700/50"
                        }`}
                      >
                        <span
                          className={`inline-block h-3.5 w-3.5 rounded-full transition-transform ${
                            codexMode === "direct" ? "translate-x-4 bg-brand-400" : "translate-x-0.5 bg-slate-400"
                          }`}
                        />
                      </button>
                    </div>

                    {/* Proxy Mode */}
                    {codexMode === "proxy" && (
                      <div className="space-y-2 pt-1 border-t border-slate-700/50">
                        <p className="text-xs text-slate-500">
                          代理地址: http://127.0.0.1:{proxyPort}
                        </p>
                      </div>
                    )}

                    {/* Model Selector (shared for both modes) */}
                    <div className="space-y-2 pt-1 border-t border-slate-700/50">
                      <label className="text-xs text-slate-400">模型</label>
                      <select
                        value={codexModel}
                        onChange={(e) => setCodexModel(e.target.value)}
                        className="w-full rounded-md border border-slate-700 bg-slate-800 px-2 py-1.5 text-xs text-slate-300"
                      >
                        {aliases.filter(a => a.targetModel).map((a) => (
                          <option key={a.aliasName} value={a.aliasName}>
                            {a.aliasName}
                          </option>
                        ))}
                        {aliases.filter(a => a.targetModel).length === 0 && (
                          <option value={codexModel}>{codexModel}</option>
                        )}
                      </select>
                      <p className="text-xs text-slate-500">
                        默认 {codexModel} · 支持 5 个官方模型
                      </p>
                    </div>

                    {/* Direct Mode */}
                    {codexMode === "direct" && (
                      <div className="space-y-2 pt-1 border-t border-slate-700/50">
                        <label className="text-xs text-slate-400">渠道</label>
                        <select
                          value={selectedChannelId}
                          onChange={(e) => setSelectedChannelId(e.target.value)}
                          className="w-full rounded-md border border-slate-700 bg-slate-800 px-2 py-1.5 text-xs text-slate-300"
                        >
                          <option value="">选择渠道...</option>
                          {directModeChannels.map((ch) => (
                            <option key={ch.id} value={ch.id}>
                              {ch.name}
                            </option>
                          ))}
                        </select>
                        {selectedChannel && (
                          <div className="text-xs text-slate-500 space-y-1">
                            <div className="flex items-center gap-1">
                              <span className="text-slate-600">URL:</span>
                              <span className="font-mono text-slate-400 truncate">{channelBaseUrl || "(空)"}</span>
                            </div>
                            <div className="flex items-center gap-1">
                              <span className="text-slate-600">协议:</span>
                              <span className="font-mono text-slate-400">{agentProtocol}</span>
                            </div>
                          </div>
                        )}
                      </div>
                    )}
                  </div>

                  {/* Apply Button */}
                  <button
                    onClick={async () => {
                      setApplyStatus({ type: null, message: "" });
                      try {
                        const aliasPayloads = aliases.map((a) => ({
                          aliasName: a.aliasName,
                          targetModel: a.targetModel,
                        }));
                        const result = await applyCodexConfig(
                          codexMode,
                          codexModel,
                          codexMode === "direct" ? selectedChannelId : undefined,
                          codexMode === "direct" ? channelBaseUrl : undefined,
                          codexMode === "direct" ? (selectedChannel?.apiKeyRef || undefined) : undefined,
                          aliasPayloads.length > 0 ? aliasPayloads : undefined,
                        );
                        setApplyStatus({ type: "success", message: result });
                        // Refresh auth key status after applying config
                        loadCodexConfig();
                      } catch (e: unknown) {
                        const msg = e instanceof Error ? e.message : String(e);
                        setApplyStatus({ type: "error", message: msg });
                      }
                    }}
                    disabled={codexMode === "direct" && !selectedChannelId}
                    className="w-full rounded-md bg-brand-600/90 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-brand-600 disabled:opacity-50"
                  >
                    应用配置
                  </button>
                </div>
              </>
            )}

            {/* ── Model Alias Management (Codex proxy mode only) ────── */}
            {selectedAgent === "Codex" && codexMode === "proxy" && (
            <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
              <p className="text-xs font-semibold text-slate-300 flex items-center gap-1.5">
                模型别名映射
              </p>

              {aliases.length === 0 ? (
                <p className="text-xs text-slate-500 text-center py-4">暂无映射</p>
              ) : (
                <div className="space-y-2">
                  {aliases.map((a, i) => (
                    <div key={a.aliasName} className="flex items-center gap-2">
                      <span className="font-mono text-xs text-slate-300 w-28 shrink-0 truncate" title={a.aliasName}>
                        {a.aliasName}
                      </span>
                      <span className="text-slate-500 text-xs">→</span>
                      <select
                        value={a.targetModel}
                        onChange={(e) => {
                          const next = [...aliases];
                          next[i] = { ...next[i], targetModel: e.target.value };
                          setAliases(next);
                        }}
                        className={`flex-1 rounded-md border px-2 py-1 text-xs font-mono ${
                          a.targetModel
                            ? "border-slate-700 bg-slate-900 text-slate-300"
                            : "border-amber-700 bg-amber-900/20 text-amber-400"
                        }`}
                      >
                        <option value="">(选择目标模型)</option>
                        {availableModels.map((n) => (
                          <option key={n} value={n}>{n}</option>
                        ))}
                      </select>
                    </div>
                  ))}
                </div>
              )}

              <p className="text-xs text-slate-500">
                {aliases.filter((a) => a.targetModel).length}/{aliases.length} 条已设置 · 点击「应用配置」保存
              </p>
            </div>
            )}

          </div>

          {/* Right: Environment Check */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-4">
            <p className="text-xs font-medium text-slate-400 flex items-center gap-2">
              {t("agents.envSummary")}
              {check && <StatusBadge status={check.status} />}
            </p>

            {!check ? (
              <div className="flex items-center justify-center py-12">
                <RefreshCw className="h-5 w-5 animate-spin text-slate-500" />
              </div>
            ) : (
              <>
                {/* Summary Grid */}
                <div className="grid grid-cols-2 gap-2">
                  <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3">
                    <p className="text-xs text-slate-500">{t("agents.binary")}</p>
                    <p className="mt-1 text-lg font-semibold tabular-nums">
                      {check.binary.filter((b) => b.installed).length}
                      <span className="text-xs font-normal text-slate-500">/{check.binary.length}</span>
                    </p>
                  </div>
                  <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3">
                    <p className="text-xs text-slate-500">{t("agents.permission")}</p>
                    <p className="mt-1 text-lg font-semibold tabular-nums">
                      {check.permission.filter((p) => p.granted).length}
                      <span className="text-xs font-normal text-slate-500">/{check.permission.length}</span>
                    </p>
                  </div>
                  <div className="rounded-lg border border-slate-800 bg-slate-900/80 p-3">
                    <p className="text-xs text-slate-500">{t("agents.network")}</p>
                    <p className="mt-1 text-lg font-semibold tabular-nums">
                      {check.network.filter((n) => n.reachable).length}
                      <span className="text-xs font-normal text-slate-500">/{check.network.length}</span>
                    </p>
                  </div>
                </div>

                {/* Binary Details */}
                <DetailsSection icon={Settings2} title={t("agents.binaryDetails")}>
                  {check.binary.map((b, i) => (
                    <div key={i} className="flex items-center justify-between px-3 py-2 text-xs">
                      <span className="text-slate-300">{b.name}</span>
                      <span className="flex items-center gap-1">
                        {b.installed ? (
                          <><CheckCircle2 className="h-3 w-3 text-emerald-400" /><span className="text-emerald-400">{b.version ?? ""}</span></>
                        ) : (
                          <><XCircle className="h-3 w-3 text-red-400" /><span className="text-red-400">{t("agents.notInstalled")}</span></>
                        )}
                      </span>
                    </div>
                  ))}
                  {check.binary.some(b => !b.installed) && (
                    <div className="px-3 py-2">
                      {depsMsg && (
                        <p className="text-xs text-slate-400 mb-2">{depsMsg}</p>
                      )}
                      <button
                        onClick={handleInstallDeps}
                        disabled={depsInstalling}
                        className="w-full rounded-md bg-brand-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-brand-700 disabled:opacity-50 transition-colors"
                      >
                        {depsInstalling ? t("agents.installing") : t("agents.installDeps", "Install CLI Dependencies")}
                      </button>
                    </div>
                  )}
                </DetailsSection>

                {/* Permissions */}
                <DetailsSection icon={ShieldCheck} title={t("agents.permissions")}>
                  {check.permission.map((p, i) => (
                    <div key={i} className="flex items-center justify-between px-3 py-2 text-xs">
                      <span className="text-slate-300">{p.name}</span>
                      {p.granted ? <CheckCircle2 className="h-3 w-3 text-emerald-400" /> : <XCircle className="h-3 w-3 text-red-400" />}
                    </div>
                  ))}
                </DetailsSection>

                {/* Network */}
                <DetailsSection icon={Network} title={t("agents.networkChecks")}>
                  {check.network.map((n, i) => (
                    <div key={i} className="flex items-center justify-between px-3 py-2 text-xs">
                      <span className="font-mono text-slate-300 truncate" title={n.target}>{n.target}</span>
                      <span className="flex items-center gap-1 ml-2 shrink-0">
                        {n.reachable ? (
                          <><CheckCircle2 className="h-3 w-3 text-emerald-400" />{n.latencyMs != null && <span className="text-emerald-400">{n.latencyMs}ms</span>}</>
                        ) : (
                          <><XCircle className="h-3 w-3 text-red-400" /><span className="text-red-400">{t("agents.unreachable")}</span></>
                        )}
                      </span>
                    </div>
                  ))}
                </DetailsSection>

                {/* Tokenless usage — last section, collapsed by default */}
                {(() => {
                  const tl = check.binary.find(b => b.name === "tokenless");
                  if (!tl?.installed) return null;
                  const tokenlessAgent = selectedAgent ? (TOKENLESS_AGENT[selectedAgent] ?? "claude") : "claude";
                  const hookMode = isHookAgent(selectedAgent);
                  return (
                    <DetailsSection icon={Terminal} title={t("agents.tokenlessUsage")}>
                      <div className="space-y-2 px-3 py-2">
                        {hookMode ? (
                          <>
                            <p className="text-xs text-slate-400">{t("agents.tokenlessInitDesc")}</p>
                            <div className="rounded-md bg-slate-950 border border-slate-800 px-3 py-2">
                              <code className="text-xs text-emerald-400 font-mono select-all">
                                tokenless init --agent {tokenlessAgent}
                              </code>
                            </div>
                            <div className="rounded-md bg-slate-950 border border-slate-800 px-3 py-2">
                              <code className="text-xs text-amber-400 font-mono select-all">
                                tokenless init --agent {tokenlessAgent} --passthrough
                              </code>
                            </div>
                            <p className="text-xs text-amber-500">{t("agents.tokenlessPassthrough")}</p>
                            <div className="rounded-md bg-slate-950 border border-slate-800 px-3 py-2">
                              <code className="text-xs text-slate-400 font-mono select-all">
                                tokenless init --agent {tokenlessAgent} --no-compress
                              </code>
                            </div>
                            <p className="text-xs text-slate-500">{t("agents.tokenlessNoCompress")}</p>
                          </>
                        ) : (
                          <>
                            <p className="text-xs text-slate-400">{t("agents.tokenlessCodexDesc")}</p>
                            <div className="rounded-md bg-slate-950 border border-slate-800 px-3 py-2">
                              <code className="text-xs text-emerald-400 font-mono select-all">
                                tokenless init --agent {tokenlessAgent}
                              </code>
                            </div>
                            <div className="rounded-md bg-slate-950 border border-slate-800 px-3 py-2">
                              <code className="text-xs text-blue-400 font-mono select-all">
                                tokenless init -g --agent {tokenlessAgent}
                              </code>
                            </div>
                            <p className="text-xs text-amber-500">{t("agents.tokenlessNotApplicable")}</p>
                          </>
                        )}
                      </div>
                    </DetailsSection>
                  );
                })()}
              </>
            )}
          </div>
        </div>
      )}

      {/* ── Dev Tools Section ──────────────────────────── */}
      <div className="mt-8 rounded-xl border border-slate-700 bg-slate-900/40 p-4 space-y-3">
        <h3 className="text-sm font-semibold text-slate-300 flex items-center gap-2">
          🔧 {t("tools.devTools", "Dev Tools")}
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
      <button
        onClick={() => setOpen(!open)}
        className="w-full flex items-center gap-1 text-xs font-medium text-slate-400 hover:text-slate-300"
      >
        <Icon className="h-3 w-3" />
        {title}
      </button>
      {open && (
        <div className="mt-1 rounded-lg border border-slate-800 bg-slate-900/80 divide-y divide-slate-800">
          {children}
        </div>
      )}
    </div>
  );
}
