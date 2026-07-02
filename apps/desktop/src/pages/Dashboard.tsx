import { useTranslation } from "react-i18next";
import { useEffect, useState } from "react";
import {
  Activity,
  Server,
  DollarSign,
  Zap,
} from "lucide-react";
import { getRealtimeCost, getProxyStatus, startProxy, stopProxy, getProjectReport, getCompressionSavings, getCostTrend } from "../invoke";
import type { RealtimeCost, ProxyStatus, TrendPoint } from "../invoke";
import InviteEntry from "../components/InviteEntry";
import RouteTopologySection from "../components/topology/RouteTopologySection";
import { LineChart, Line, XAxis, YAxis, Tooltip, ResponsiveContainer } from "recharts";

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
  const [todayRequests, setTodayRequests] = useState<number>(0);
  const [todaySavedTokens, setTodaySavedTokens] = useState<number>(0);
  const [proxyLoading, setProxyLoading] = useState(false);
  const [_costLoading, setCostLoading] = useState(false);
  const [trendDays, setTrendDays] = useState(7);
  const [costTrend, setCostTrend] = useState<TrendPoint[]>([]);
  const [tokenTrend, setTokenTrend] = useState<TrendPoint[]>([]);

  // Fetch daily trends
  useEffect(() => {
    getCostTrend("", trendDays, "daily")
      .then(data => {
        setCostTrend(data);
        setTokenTrend(data);
      })
      .catch(() => {});
  }, [trendDays]);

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
        <div className="flex items-center gap-3">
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
      </div>

      {/* Health Cards */}
      {proxy?.running && (
        <div className="grid grid-cols-2 gap-3">
          <div className="rounded-lg border border-slate-700 bg-slate-800/50 px-4 py-3">
            <p className="text-xs text-slate-400">{t("dashboard.totalChannels")}</p>
            <p className="text-2xl font-bold text-slate-200">{proxy.totalChannels ?? "--"}</p>
          </div>
          <div className="rounded-lg border border-emerald-500/20 bg-emerald-500/5 px-4 py-3">
            <p className="text-xs text-slate-400">{t("dashboard.healthyChannels")}</p>
            <p className="text-2xl font-bold text-emerald-400">{proxy.healthyChannels ?? "--"}</p>
          </div>
        </div>
      )}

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
        <p className="mt-2 text-[11px] text-slate-500">
          💡 {t("dashboard.costDisclaimer")}
        </p>
      </section>

      {/* Trend Charts */}
      <section>
        <div className="flex items-center justify-between mb-3">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
            趋势图表
          </h3>
          <select
            value={trendDays}
            onChange={(e) => setTrendDays(Number(e.target.value))}
            className="rounded-md border border-slate-700 bg-slate-800 px-2 py-1 text-xs text-slate-300"
          >
            <option value={1}>今天</option>
            <option value={7}>最近 7 天</option>
            <option value={30}>最近 30 天</option>
          </select>
        </div>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {/* Cost Trend */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
            <h4 className="text-xs font-medium text-slate-400 mb-3">成本趋势 ($)</h4>
            <div className="h-40">
              <ResponsiveContainer width="100%" height="100%">
                <LineChart
                  data={costTrend.map((t: TrendPoint) => {
                    const d = new Date(t.ts);
                    return {
                      label: `${d.getMonth() + 1}/${d.getDate()}`,
                      cost: Number(t.cost),
                      tokens: Number(t.tokens),
                    };
                  })}
                >
                  <XAxis dataKey="label" tick={{ fontSize: 10, fill: "#94a3b8" }} axisLine={{ stroke: "#334155" }} tickLine={false} />
                  <YAxis tick={{ fontSize: 10, fill: "#94a3b8" }} axisLine={{ stroke: "#334155" }} tickLine={false} tickFormatter={(v: number) => `$${v.toFixed(2)}`} width={55} />
                  <Tooltip contentStyle={{ background: "#1e293b", border: "1px solid #334155", borderRadius: 8, fontSize: 12, color: "#e2e8f0" }} formatter={(v: number) => [`$${Number(v).toFixed(4)}`, "Cost"]} />
                  <Line type="monotone" dataKey="cost" stroke="#3b82f6" strokeWidth={2} dot={{ r: 2, fill: "#3b82f6" }} />
                </LineChart>
              </ResponsiveContainer>
            </div>
          </div>
          {/* Token Trend */}
          <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4">
            <h4 className="text-xs font-medium text-slate-400 mb-3">Token 趋势</h4>
            <div className="h-40">
              <ResponsiveContainer width="100%" height="100%">
                <LineChart
                  data={tokenTrend.map((t: TrendPoint) => {
                    const d = new Date(t.ts);
                    return {
                      label: `${d.getMonth() + 1}/${d.getDate()}`,
                      tokens: Number(t.tokens),
                    };
                  })}
                >
                  <XAxis dataKey="label" tick={{ fontSize: 10, fill: "#94a3b8" }} axisLine={{ stroke: "#334155" }} tickLine={false} />
                  <YAxis tick={{ fontSize: 10, fill: "#94a3b8" }} axisLine={{ stroke: "#334155" }} tickLine={false} tickFormatter={(v:number) => v >= 1_000_000 ? `${(v/1_000_000).toFixed(1)}M` : v >= 1_000 ? `${(v/1_000).toFixed(1)}K` : String(v)} width={55} />
                  <Tooltip contentStyle={{ background: "#1e293b", border: "1px solid #334155", borderRadius: 8, fontSize: 12, color: "#e2e8f0" }} formatter={(v: number) => {
                      const n = Number(v);
                      return [n >= 1_000_000 ? `${(n/1_000_000).toFixed(2)}M` : n >= 1_000 ? `${(n/1_000).toFixed(1)}K` : n.toLocaleString(), "Tokens"];
                    }} />
                  <Line type="monotone" dataKey="tokens" stroke="#10b981" strokeWidth={2} dot={{ r: 2, fill: "#10b981" }} />
                </LineChart>
              </ResponsiveContainer>
            </div>
          </div>
        </div>
      </section>

      {/* Model Route Topology */}
      <RouteTopologySection />

      <InviteEntry variant="dashboard-card" />
    </div>
  );
}
