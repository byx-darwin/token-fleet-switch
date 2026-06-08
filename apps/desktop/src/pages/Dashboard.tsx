import { useTranslation } from "react-i18next";
import { useEffect, useState } from "react";
import {
  Activity,
  Server,
  DollarSign,
  Zap,
  CheckCircle2,
} from "lucide-react";
import { getRealtimeCost, getProxyStatus, startProxy, stopProxy, getSwitchLogs, getProjectReport, getCompressionSavings, listAgentConfigs } from "../invoke";
import type { RealtimeCost, ProxyStatus, SwitchLog, AgentConfigSummary } from "../invoke";

function StatCard({
  title,
  value,
  subtitle,
  icon: Icon,
  trend,
}: {
  title: string;
  value: string;
  subtitle: string;
  icon: React.ComponentType<{ className?: string }>;
  trend?: "up" | "down" | "neutral";
}): React.JSX.Element {
  const trendColor =
    trend === "up"
      ? "text-emerald-400"
      : trend === "down"
        ? "text-red-400"
        : "text-slate-400";

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900/80 p-5 transition-colors hover:border-slate-700">
      <div className="flex items-start justify-between">
        <div className="space-y-1">
          <p className="text-xs font-medium text-slate-400">{title}</p>
          <p className="text-2xl font-bold tracking-tight">{value}</p>
        </div>
        <div className="rounded-lg bg-slate-800 p-2">
          <Icon className="h-4 w-4 text-slate-400" />
        </div>
      </div>
      <p className={`mt-3 text-xs ${trendColor}`}>{subtitle}</p>
    </div>
  );
}

export default function Dashboard(): React.JSX.Element {
  const { t } = useTranslation();
  const [realtime, setRealtime] = useState<RealtimeCost | null>(null);
  const [proxy, setProxy] = useState<ProxyStatus | null>(null);
  const [switchLogs, setSwitchLogs] = useState<SwitchLog[]>([]);
  const [todayRequests, setTodayRequests] = useState<number>(0);
  const [todaySavedTokens, setTodaySavedTokens] = useState<number>(0);
  const [agentConfigs, setAgentConfigs] = useState<AgentConfigSummary[]>([]);
  const [proxyLoading, setProxyLoading] = useState(false);
  const [_costLoading, setCostLoading] = useState(false);

  const handleToggleProxy = async (): Promise<void> => {
    setProxyLoading(true);
    try {
      if (proxy?.running) {
        await stopProxy();
      } else {
        await startProxy();
      }
      const status = await getProxyStatus();
      setProxy(status);
    } catch { /* ignore */ }
    setProxyLoading(false);
  };

  // Initial proxy fetch
  useEffect(() => {
    getProxyStatus()
      .then(setProxy)
      .catch(() => { /* backend not connected yet */ });
    listAgentConfigs()
      .then(cfgs => setAgentConfigs(cfgs))
      .catch(() => {});
  }, []);

  // Poll proxy status every 10s
  useEffect(() => {
    const check = async (): Promise<void> => {
      try {
        const status = await getProxyStatus();
        setProxy(status);
      } catch {
        setProxy(null);
      }
    };
    void check();
    const interval = setInterval(check, 10_000);
    return () => clearInterval(interval);
  }, []);

  // Poll switch logs every 30s
  useEffect(() => {
    const fetch = async (): Promise<void> => {
      try {
        const logs = await getSwitchLogs(5);
        setSwitchLogs(logs);
      } catch { /* ignore */ }
    };
    void fetch();
    const interval = setInterval(fetch, 30_000);
    return () => clearInterval(interval);
  }, []);

  // Poll realtime cost + today stats every 30s
  useEffect(() => {
    const fetch = async (): Promise<void> => {
      try {
        const [cost, report, savings] = await Promise.all([
          getRealtimeCost(""),
          getProjectReport("", 1),
          getCompressionSavings("", 1),
        ]);
        setRealtime(cost);
        setTodayRequests(report.totalRequests ?? 0);
        setTodaySavedTokens(savings.totalSavedTokens);
        setCostLoading(false);
      } catch {
        /* backend not connected yet — keep previous data */
      }
    };
    setCostLoading(true);
    void fetch();
    const interval = setInterval(fetch, 30_000);
    return () => clearInterval(interval);
  }, []);

  const cost = realtime ?? {
    sessionCost: 0,
    todayCost: 0,
    monthCost: 0,
  };

  const formatCost = (c: unknown): string => `$${Number(c ?? 0).toFixed(2)}`;
  const formatTokens = (n: unknown): string => {
    const v = Number(n ?? 0);
    if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
    if (v >= 1_000) return `${(v / 1_000).toFixed(1)}K`;
    return String(v);
  };

  return (
    <div className="space-y-6">
      {/* Proxy Status */}
      <div className="rounded-lg border border-slate-800 bg-slate-900/80 px-4 py-3">
        <div className="flex items-center gap-2">
          <span
            className={`inline-block h-2 w-2 rounded-full ${
              proxy === null
                ? "bg-slate-500"
                : proxy.running
                  ? "bg-emerald-500"
                  : "bg-red-500"
            }`}
          />
          <span className="text-sm text-slate-300">
            {proxy === null
              ? t("agents.proxyUnknown")
              : proxy.running
                ? t("agents.proxyRunning")
                : t("agents.proxyStopped")}
          </span>
          {proxy?.running && proxy.port && (
            <span className="text-xs text-slate-500">
              :{proxy.port}
              {proxy.pid && <> · PID {proxy.pid}</>}
              {proxy.uptimeSecs != null && <> · {Math.floor(proxy.uptimeSecs / 60)}m up</>}
            </span>
          )}
          <button
            onClick={handleToggleProxy}
            disabled={proxyLoading}
            className={`ml-auto rounded-md px-3 py-1 text-xs font-medium transition-colors ${
              proxy?.running
                ? "bg-red-600/20 text-red-400 hover:bg-red-600/30"
                : "bg-emerald-600/20 text-emerald-400 hover:bg-emerald-600/30"
            } disabled:opacity-50`}
          >
            {proxyLoading ? "..." : proxy?.running ? "Stop" : "Start"}
          </button>
        </div>
        {proxy?.running && (
          <div className="mt-2 flex gap-4 text-xs text-slate-500">
            <span>
              {t("dashboard.healthy")}: <span className="text-emerald-400">{proxy.healthyChannels ?? "--"}</span>
            </span>
            <span>
              {t("dashboard.total")}: <span className="text-slate-300">{proxy.totalChannels ?? "--"}</span>
            </span>
          </div>
        )}
      </div>

      {/* Realtime Cost */}
      <section>
        <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
          {t("dashboard.realtimeCost")}
        </h3>
        <div className="grid grid-cols-4 gap-3">
          <StatCard
            title={t("dashboard.todayCost")}
            value={formatCost(cost.todayCost)}
            subtitle={t("dashboard.utcToday")}
            icon={DollarSign}
            trend="neutral"
          />
          <StatCard
            title={t("dashboard.monthCost")}
            value={formatCost(cost.monthCost)}
            subtitle={t("dashboard.currentBillingPeriod")}
            icon={Server}
            trend="neutral"
          />
          <StatCard
            title={t("dashboard.todayRequests")}
            value={String(todayRequests)}
            subtitle=""
            icon={Activity}
            trend="neutral"
          />
          <StatCard
            title={t("dashboard.tokensSaved")}
            value={formatTokens(todaySavedTokens)}
            subtitle=""
            icon={Zap}
            trend="neutral"
          />
        </div>
      </section>

      {/* Active Agents */}
      <section>
        <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
          {t("dashboard.activeAgents", "Active Agents")}
        </h3>
        <div className="grid grid-cols-2 gap-2">
          {agentConfigs.length === 0 ? (
            <div className="col-span-2 px-4 py-4 text-center text-xs text-slate-500">
              No agents configured
            </div>
          ) : (
            agentConfigs.map(cfg => (
              <div key={cfg.agentType} className="flex items-center gap-2 rounded-lg border border-slate-800 bg-slate-900/60 px-3 py-2">
                {cfg.hooksInstalled
                  ? <CheckCircle2 className="h-3 w-3 text-emerald-400" />
                  : <div className="h-3 w-3 rounded-full border border-slate-600" />
                }
                <span className="text-xs text-slate-300">{cfg.displayName}</span>
                <span className="ml-auto text-xs text-slate-500">
                  {cfg.hooksInstalled ? `${cfg.projectCount} projects` : "hooks not installed"}
                </span>
              </div>
            ))
          )}
        </div>
      </section>

      {/* Recent Channel Switches */}
      <section>
        <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
          {t("dashboard.recentSwitches")}
        </h3>
        <div className="rounded-xl border border-slate-800 bg-slate-900/60 overflow-hidden">
          {switchLogs.length === 0 ? (
            <div className="px-4 py-6 text-center text-xs text-slate-500">
              No recent switches
            </div>
          ) : (
            <div className="divide-y divide-slate-800">
              {switchLogs.map((log) => (
                <div key={log.id} className="flex items-center gap-3 px-4 py-2.5 text-xs">
                  <span className="text-slate-500 w-16 shrink-0">
                    {new Date(log.createdAt).toLocaleTimeString()}
                  </span>
                  <span className="text-slate-400 truncate">{log.fromChannelId}</span>
                  <span className="text-slate-600">→</span>
                  <span className="text-slate-300 truncate">{log.toChannelId}</span>
                  <span className="ml-auto text-slate-500 truncate">{log.reason}</span>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>
    </div>
  );
}
