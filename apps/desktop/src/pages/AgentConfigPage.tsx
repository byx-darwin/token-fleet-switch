import { useTranslation } from "react-i18next";
import { useEffect, useState, useCallback, useMemo } from "react";
import {
  CheckCircle2,
  AlertTriangle,
  XCircle,
  ShieldCheck,
  RefreshCw,
  Settings2,
  FileText,
  Network,
  Key,
  ArrowRightLeft,
  Code2,
} from "lucide-react";
import { ACTIVE_AGENTS, listAgentConfigs, checkEnvironment, checkAgentBinaries, downloadCliDeps, installHooks, getClaudeCurrentSettings, applyProxyConfig, applyDirectConfig, listAvailableChannels } from "../invoke";
import type { AgentConfigSummary, EnvCheckResult, AgentType, InstallResult, ClaudeConfigResponse, AvailableChannel } from "../invoke";

function maskToken(token: string | undefined): string {
  if (!token) return "--";
  if (token.length <= 8) return token;
  return token.slice(0, 8) + "***";
}

function maskJsonContent(json: string): string {
  return json.replace(/"ANTHROPIC_AUTH_TOKEN"\s*:\s*"[^"]*"/g, '"ANTHROPIC_AUTH_TOKEN": "[REDACTED]"');
}

function StatusBadge({ status }: { status: string }): React.JSX.Element {
  const config = {
    Ready: {
      icon: CheckCircle2,
      color: "text-emerald-400",
      bg: "bg-emerald-400/10",
      border: "border-emerald-400/20",
    },
    Partial: {
      icon: AlertTriangle,
      color: "text-amber-400",
      bg: "bg-amber-400/10",
      border: "border-amber-400/20",
    },
    NotReady: {
      icon: XCircle,
      color: "text-red-400",
      bg: "bg-red-400/10",
      border: "border-red-400/20",
    },
  }[status] ?? {
    icon: AlertTriangle,
    color: "text-slate-400",
    bg: "bg-slate-400/10",
    border: "border-slate-400/20",
  };

  const Icon = config.icon;

  return (
    <span
      className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs ${config.border} ${config.bg} ${config.color}`}
    >
      <Icon className="h-3 w-3" />
      {status}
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
  const [installing, setInstalling] = useState(false);
  const [installResult, setInstallResult] = useState<InstallResult | null>(null);
  const [installError, setInstallError] = useState<string | null>(null);
  const [cliDepsInstalling, setCliDepsInstalling] = useState(false);
  const [cliDepsError, setCliDepsError] = useState<string | null>(null);

  // Claude config state
  const [claudeConfig, setClaudeConfig] = useState<ClaudeConfigResponse | null>(null);
  const [claudeMode, setClaudeMode] = useState<"proxy" | "direct">("proxy");
  const [claudeChannels, setClaudeChannels] = useState<AvailableChannel[]>([]);
  const [claudeChannelsLoading, setClaudeChannelsLoading] = useState(false);
  const [selectedDirectChannel, setSelectedDirectChannel] = useState("");
  const [applyStatus, setApplyStatus] = useState<{ type: "success" | "error" | null; message: string }>({ type: null, message: "" });

  // Model mapping state
  const [allChannelModelNames, setAllChannelModelNames] = useState<string[]>([]);
  const [availableModels, setAvailableModels] = useState<string[]>([]);
  const [modelMappings, setModelMappings] = useState([
    { label: "主模型", value: "claude-sonnet-4-6" },
    { label: "Haiku", value: "claude-haiku-4-5" },
    { label: "Sonnet", value: "claude-sonnet-4-6" },
    { label: "Opus", value: "claude-opus-4-7" },
  ]);

  // Filter model mapping dropdowns to selected channel's models in direct mode
  useEffect(() => {
    if (claudeMode === "direct" && selectedDirectChannel) {
      const ch = claudeChannels.find((c) => c.id === selectedDirectChannel);
      if (ch) {
        setAvailableModels(ch.models.map((m) => m.clientName).sort());
        return;
      }
    }
    setAvailableModels(allChannelModelNames);
  }, [selectedDirectChannel, claudeMode, claudeChannels, allChannelModelNames]);

  // For direct mode: preview JSON with the selected channel's ANTHROPIC_BASE_URL
  const getChannelFullUrl = useCallback((ch: AvailableChannel): string => {
    for (const model of ch.models) {
      try {
        const protocols: Array<{ protocol: string; path?: string }> = JSON.parse(model.protocols);
        const claude = protocols.find((p) => p.protocol === "AnthropicMessages");
        if (claude?.path) return ch.baseUrl + claude.path;
      } catch { /* skip malformed protocols */ }
    }
    return ch.baseUrl;
  }, []);

  const displayContent = useMemo(() => {
    // Start from actual local file content, modify env fields only
    if (claudeConfig?.rawContent) {
      try {
        const parsed = JSON.parse(claudeConfig.rawContent);
        if (typeof parsed !== "object" || parsed === null) throw new Error("not object");
        if (!parsed.env || typeof parsed.env !== "object") parsed.env = {};

        // Override ANTHROPIC_BASE_URL based on selected mode
        if (claudeMode === "direct" && selectedDirectChannel) {
          const ch = claudeChannels.find((c) => c.id === selectedDirectChannel);
          if (ch) {
            parsed.env["ANTHROPIC_BASE_URL"] = getChannelFullUrl(ch);
            parsed.env["ANTHROPIC_AUTH_TOKEN"] = `(渠道: ${ch.name})`;
          }
        }
        // For proxy mode, keep the existing proxy URL (or default)
        if (claudeMode === "proxy") {
          const existingUrl = parsed.env["ANTHROPIC_BASE_URL"];
          if (!existingUrl?.startsWith("http://127.0.0.1:")) {
            parsed.env["ANTHROPIC_BASE_URL"] = "http://127.0.0.1:11837";
          }
          const existingToken = parsed.env["ANTHROPIC_AUTH_TOKEN"];
          if (!existingToken || existingToken.startsWith("sk-") || existingToken.startsWith("(渠道")) {
            parsed.env["ANTHROPIC_AUTH_TOKEN"] = "(点击应用后生成)";
          }
        }

        // Override model mapping env vars from dropdowns
        parsed.env["ANTHROPIC_MODEL"] = modelMappings[0]?.value ?? parsed.env["ANTHROPIC_MODEL"];
        parsed.env["ANTHROPIC_DEFAULT_HAIKU_MODEL"] = modelMappings[1]?.value ?? parsed.env["ANTHROPIC_DEFAULT_HAIKU_MODEL"];
        parsed.env["ANTHROPIC_DEFAULT_SONNET_MODEL"] = modelMappings[2]?.value ?? parsed.env["ANTHROPIC_DEFAULT_SONNET_MODEL"];
        parsed.env["ANTHROPIC_DEFAULT_OPUS_MODEL"] = modelMappings[3]?.value ?? parsed.env["ANTHROPIC_DEFAULT_OPUS_MODEL"];

        return JSON.stringify(parsed, null, 2);
      } catch {
        // If parsing fails, fall through to fallback
      }
    }

    // No local file yet — build a minimal preview
    if (claudeConfig) {
      const fallbackEnv: Record<string, string> = {};
      fallbackEnv["ANTHROPIC_BASE_URL"] = claudeConfig.env?.["ANTHROPIC_BASE_URL"] ?? "http://127.0.0.1:11837";
      fallbackEnv["ANTHROPIC_AUTH_TOKEN"] = claudeConfig.env?.["ANTHROPIC_AUTH_TOKEN"] ?? "(点击应用后生成)";
      fallbackEnv["ANTHROPIC_MODEL"] = modelMappings[0]?.value ?? "...";
      fallbackEnv["ANTHROPIC_DEFAULT_HAIKU_MODEL"] = modelMappings[1]?.value ?? "...";
      fallbackEnv["ANTHROPIC_DEFAULT_SONNET_MODEL"] = modelMappings[2]?.value ?? "...";
      fallbackEnv["ANTHROPIC_DEFAULT_OPUS_MODEL"] = modelMappings[3]?.value ?? "...";
      return JSON.stringify({ env: fallbackEnv }, null, 2);
    }

    return "";
  }, [claudeMode, selectedDirectChannel, claudeChannels, claudeConfig, getChannelFullUrl, modelMappings]);

  const ALL_AGENTS = ACTIVE_AGENTS;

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
      setClaudeChannelsLoading(true);
      listAvailableChannels()
        .then((chs) => {
          // Only show healthy channels with model bindings
          const withModels = chs.filter((ch) => ch.models.length > 0 && ch.healthStatus === "Healthy");
          setClaudeChannels(withModels);
          // Init model names from all channels' bound models
          const names = new Set<string>();
          for (const ch of withModels) {
            for (const m of ch.models) names.add(m.clientName);
          }
          const sorted = [...names].sort();
          setAllChannelModelNames(sorted);
          setAvailableModels(sorted);
        })
        .catch(() => setClaudeChannels([]))
        .finally(() => setClaudeChannelsLoading(false));
    }
  };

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

  const handleInstallCliDeps = async (): Promise<void> => {
    setCliDepsInstalling(true);
    setCliDepsError(null);
    try {
      await downloadCliDeps();
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setCliDepsError(msg);
    } finally {
      setCliDepsInstalling(false);
    }
  };

  const handleSelectAgent = (agent: AgentType): void => {
    setSelectedAgent(agent);
    setInstallResult(null);
    setInstallError(null);
    setCliDepsError(null);
    setApplyStatus({ type: null, message: "" });
    loadClaudeConfig(agent);
  };

  const handleInstallHooks = async (): Promise<void> => {
    if (!selectedAgent) return;
    setInstalling(true);
    setInstallResult(null);
    setInstallError(null);
    try {
      const result = await installHooks(selectedAgent, undefined, false);
      setInstallResult(result);
      const c = await listAgentConfigs();
      setConfigs(c);
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setInstallResult({ agent: selectedAgent, success: false });
      setInstallError(msg);
    } finally {
      setInstalling(false);
    }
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
    if (!selectedDirectChannel) return;
    setApplyStatus({ type: null, message: "" });
    try {
      const result = await applyDirectConfig(
        selectedDirectChannel,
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
                      onClick={() => setClaudeMode(claudeMode === "proxy" ? "direct" : "proxy")}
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
                      <select
                        value={selectedDirectChannel}
                        onChange={(e) => setSelectedDirectChannel(e.target.value)}
                        disabled={claudeChannelsLoading}
                        className="w-full rounded-md border border-slate-700 bg-slate-800 px-2 py-1.5 text-xs text-slate-300 focus:border-brand-500 focus:outline-none disabled:opacity-50"
                      >
                        <option value="">{claudeChannelsLoading ? t("agents.loadingChannels") : t("agents.selectChannel")}</option>
                        {claudeChannels.map((ch) => (
                          <option key={ch.id} value={ch.id}>
                            {ch.name} ({ch.healthStatus})
                          </option>
                        ))}
                      </select>
                      <button
                        onClick={handleApplyDirectConfig}
                        disabled={!selectedDirectChannel}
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

          </div>

          {/* Right: Environment Check */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-4">
            {/* Not installed: show install prompt instead of env check */}
            {!configs.some((c) => c.agentType === selectedAgent && c.hooksInstalled) ? (
              <div className="space-y-3">
                <p className="text-xs font-semibold text-slate-300 flex items-center gap-1.5">
                  <ShieldCheck className="h-3.5 w-3.5" />
                  {t("agents.hooksConfig")}
                </p>
                <p className="text-xs text-slate-500">{t("agents.hooksNotInstalled")}</p>
                {installResult && (
                  <div className={`rounded-lg border px-3 py-2 text-xs ${
                    installResult.success
                      ? "border-emerald-800 bg-emerald-900/20 text-emerald-400"
                      : "border-red-800 bg-red-900/20 text-red-400"
                  }`}>
                    {installResult.success ? t("agents.installSuccess") : t("agents.installFailed")}
                    {installResult.hooks_path && (
                      <span className="ml-1 font-mono text-slate-400">{installResult.hooks_path}</span>
                    )}
                  </div>
                )}
                {installError && (
                  <div className="rounded-lg border border-red-800 bg-red-900/20 px-3 py-2 text-xs text-red-400 break-all">
                    {installError}
                  </div>
                )}
                {cliDepsError && (
                  <div className="rounded-lg border border-red-800 bg-red-900/20 px-3 py-2 text-xs text-red-400 break-all">
                    {cliDepsError}
                  </div>
                )}
                <div className="flex gap-2">
                  <button
                    onClick={handleInstallCliDeps}
                    disabled={cliDepsInstalling}
                    className="flex-1 rounded-md border border-brand-600/50 bg-brand-600/10 px-3 py-2 text-xs font-medium text-brand-400 transition-colors hover:bg-brand-600/20 disabled:opacity-50"
                  >
                    {cliDepsInstalling ? t("agents.installing") : "安装 CLI 依赖"}
                  </button>
                  <button
                    onClick={handleInstallHooks}
                    disabled={installing}
                    className="flex-1 rounded-md bg-brand-600 px-3 py-2 text-xs font-medium text-white transition-colors hover:bg-brand-700 disabled:opacity-50"
                  >
                    {installing ? t("agents.installing") : t("agents.installHooks")}
                  </button>
                </div>
              </div>
            ) : (
              <>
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
                    <p className="text-xs text-slate-500">{t("agents.config")}</p>
                    <p className="mt-1 text-lg font-semibold tabular-nums">
                      {check.config.filter((c) => c.exists).length}
                      <span className="text-xs font-normal text-slate-500">/{check.config.length}</span>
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
                </DetailsSection>

                {/* Config Files */}
                <DetailsSection icon={FileText} title={t("agents.configFiles")}>
                  {check.config.map((c, i) => (
                    <div key={i} className="px-3 py-2 text-xs">
                      <div className="flex items-center justify-between">
                        <span className="font-mono text-slate-300 truncate" title={c.path}>{c.path}</span>
                        <span className="flex items-center gap-1 ml-2 shrink-0">
                          {c.exists ? (
                            <><CheckCircle2 className="h-3 w-3 text-emerald-400" /><span className="text-emerald-400">{t("agents.exists")}</span></>
                          ) : (
                            <><XCircle className="h-3 w-3 text-slate-600" /><span className="text-slate-500">{t("agents.missing")}</span></>
                          )}
                        </span>
                      </div>
                      {c.exists && c.validJson === false && <p className="mt-1 text-red-400">{t("agents.invalidJson")}</p>}
                    </div>
                  ))}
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
              </>
            )}
              </>
            )}
          </div>
        </div>
      )}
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
