import { useTranslation } from "react-i18next";
import { useEffect, useState } from "react";
import {
  Bot,
  CheckCircle2,
  AlertTriangle,
  XCircle,
  Wrench,
  ShieldCheck,
  Trash2,
  RefreshCw,
} from "lucide-react";
import { listAgentConfigs, checkAgentEnv } from "../invoke";
import type { AgentConfig, EnvCheckResult, AgentType } from "../invoke";

const AGENT_LABELS: Record<AgentType, string> = {
  ClaudeCode: "Claude Code",
  Cursor: "Cursor",
  Windsurf: "Windsurf",
  Cline: "Cline",
  KiloCode: "Kilo Code",
  Antigravity: "Antigravity",
  Augment: "Augment Code",
  GeminiCli: "Gemini CLI",
  Copilot: "Copilot",
  OpenCode: "OpenCode",
  Hermes: "Hermes",
  Pi: "Pi",
};

function StatusBadge({ status }: { status: string }) {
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

export default function AgentConfigPage() {
  const { t } = useTranslation();
  const [configs, setConfigs] = useState<AgentConfig[]>([]);
  const [envChecks, setEnvChecks] = useState<Record<string, EnvCheckResult>>(
    {},
  );
  const [loading, setLoading] = useState(true);
  const [checking, setChecking] = useState(false);

  const fetchData = async () => {
    setLoading(true);
    try {
      const c = await listAgentConfigs();
      setConfigs(c);
    } catch {
      // Backend not yet connected
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    fetchData();
  }, []);

  const handleCheckAll = async () => {
    setChecking(true);
    const results: Record<string, EnvCheckResult> = {};
    const types: AgentType[] = [
      "ClaudeCode",
      "Cursor",
      "Windsurf",
      "Cline",
      "KiloCode",
      "Antigravity",
      "Augment",
      "GeminiCli",
      "Copilot",
      "OpenCode",
      "Hermes",
      "Pi",
    ];

    for (const agent of types) {
      try {
        results[agent] = await checkAgentEnv(agent);
      } catch {
        // Skip agents that can't be checked
      }
    }
    setEnvChecks(results);
    setChecking(false);
  };

  return (
    <div className="space-y-6">
      {/* Page Title */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold">{t("agents.title")}</h2>
          <p className="text-sm text-slate-400">
            {t("agents.subtitle")}
          </p>
        </div>
        <button
          onClick={handleCheckAll}
          disabled={checking}
          className="inline-flex items-center gap-2 rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-700 disabled:opacity-50"
        >
          <RefreshCw
            className={`h-4 w-4 ${checking ? "animate-spin" : ""}`}
          />
          {checking ? t("agents.checking") : t("agents.checkAll")}
        </button>
      </div>

      {loading ? (
        <div className="flex items-center justify-center py-16">
          <Bot className="h-5 w-5 animate-pulse text-slate-400" />
        </div>
      ) : (
        <div className="space-y-4">
          {/* Agent Status Grid */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("agents.status")}
            </h3>
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
              {(Object.keys(AGENT_LABELS) as AgentType[]).map((agent) => {
                const check = envChecks[agent];
                const config = configs.find((c) => c.agentType === agent);

                return (
                  <div
                    key={agent}
                    className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 transition-colors hover:border-slate-700"
                  >
                    <div className="flex items-start justify-between">
                      <div>
                        <p className="text-sm font-medium">
                          {t(`agents.types.${agent}`)}
                        </p>
                        <p className="text-xs text-slate-500">{agent}</p>
                      </div>
                      {check ? (
                        <StatusBadge status={check.status} />
                      ) : (
                        <span className="text-xs text-slate-500">{t("agents.noData")}</span>
                      )}
                    </div>

                    {/* Check Details */}
                    {check && (
                      <div className="mt-3 space-y-1.5 border-t border-slate-800 pt-3">
                        <div className="flex items-center justify-between text-xs">
                          <span className="text-slate-400">{t("agents.binary")}</span>
                          <span
                            className={
                              check.binary.every((b) => b.installed)
                                ? "text-emerald-400"
                                : "text-red-400"
                            }
                          >
                            {check.binary.filter((b) => b.installed).length}/
                            {check.binary.length}
                          </span>
                        </div>
                        <div className="flex items-center justify-between text-xs">
                          <span className="text-slate-400">{t("agents.config")}</span>
                          <span
                            className={
                              check.config.every(
                                (c) => c.exists && c.validJson !== false,
                              )
                                ? "text-emerald-400"
                                : "text-red-400"
                            }
                          >
                            {check.config.filter((c) => c.exists).length}/
                            {check.config.length}
                          </span>
                        </div>
                        <div className="flex items-center justify-between text-xs">
                          <span className="text-slate-400">{t("agents.permission")}</span>
                          <span
                            className={
                              check.permission.every((p) => p.granted)
                                ? "text-emerald-400"
                                : "text-red-400"
                            }
                          >
                            {check.permission.filter((p) => p.granted).length}/
                            {check.permission.length}
                          </span>
                        </div>
                        <div className="flex items-center justify-between text-xs">
                          <span className="text-slate-400">{t("agents.network")}</span>
                          <span
                            className={
                              check.network.some((n) => n.reachable)
                                ? "text-emerald-400"
                                : "text-red-400"
                            }
                          >
                            {check.network.filter((n) => n.reachable).length}/
                            {check.network.length}
                          </span>
                        </div>
                      </div>
                    )}

                    {/* Action Buttons */}
                    <div className="mt-3 flex gap-2 border-t border-slate-800 pt-3">
                      <button
                        disabled
                        className="flex-1 inline-flex items-center justify-center gap-1 rounded-lg bg-brand-600/10 px-2 py-1.5 text-xs text-brand-400 transition-colors hover:bg-brand-600/20 disabled:opacity-30"
                      >
                        <Wrench className="h-3 w-3" />
                        {t("agents.install")}
                      </button>
                      <button
                        disabled
                        className="flex-1 inline-flex items-center justify-center gap-1 rounded-lg bg-slate-800 px-2 py-1.5 text-xs text-slate-400 transition-colors hover:bg-slate-700 disabled:opacity-30"
                      >
                        <Trash2 className="h-3 w-3" />
                        {t("agents.remove")}
                      </button>
                    </div>

                    {/* Hooks Indicator */}
                    {config && (
                      <div className="mt-2 flex items-center gap-1 text-xs text-slate-500">
                        <ShieldCheck
                          className={`h-3 w-3 ${config.hooksInstalled ? "text-emerald-400" : "text-slate-600"}`}
                        />
                        {config.hooksInstalled
                          ? t("agents.hooksInstalled")
                          : t("agents.hooksNotInstalled")}
                        {config.projectPath && (
                          <span className="ml-1 truncate text-slate-600">
                            ({config.projectPath})
                          </span>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </section>

          {/* Configs Table */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("agents.configs")} ({configs.length})
            </h3>
            {configs.length === 0 ? (
              <div className="rounded-xl border border-slate-800 bg-slate-900/60 py-12 text-center">
                <Bot className="mx-auto mb-3 h-8 w-8 text-slate-500" />
                <p className="text-sm text-slate-500">
                  {t("agents.noConfigs")}
                </p>
              </div>
            ) : (
              <div className="rounded-xl border border-slate-800 bg-slate-900/60 overflow-hidden">
                <table className="w-full text-sm">
                  <thead>
                    <tr className="border-b border-slate-800 text-xs text-slate-400">
                      <th className="px-4 py-3 text-left font-medium">
                        {t("agents.agent")}
                      </th>
                      <th className="px-4 py-3 text-left font-medium">
                        {t("agents.project")}
                      </th>
                      <th className="px-4 py-3 text-left font-medium">
                        {t("agents.hooks")}
                      </th>
                      <th className="px-4 py-3 text-right font-medium">
                        {t("agents.modelMappings")}
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {configs.map((c) => (
                      <tr
                        key={c.id}
                        className="border-b border-slate-800/50"
                      >
                        <td className="px-4 py-3">
                          <span className="text-xs font-medium">
                            {t(`agents.types.${c.agentType}`)}
                          </span>
                        </td>
                        <td className="px-4 py-3 font-mono text-xs text-slate-400">
                          {c.projectPath || t("agents.global")}
                        </td>
                        <td className="px-4 py-3">
                          {c.hooksInstalled ? (
                            <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                          ) : (
                            <XCircle className="h-3.5 w-3.5 text-slate-600" />
                          )}
                        </td>
                        <td className="px-4 py-3 text-right tabular-nums">
                          {c.modelMapping?.length ?? 0}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
