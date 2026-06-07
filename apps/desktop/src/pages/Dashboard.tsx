import { useTranslation } from "react-i18next";
import { useEffect, useState } from "react";
import {
  Activity,
  Server,
  DollarSign,
  Zap,
  AlertTriangle,
  CheckCircle2,
  Clock,
  XCircle,
} from "lucide-react";
import { getHealthStatus, getRealtimeCost, getProxyStatus } from "../invoke";
import type { HealthOverview, RealtimeCost, ProxyStatus } from "../invoke";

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

function HealthCard({ status, count, label }: { status: string; count: number; label: string }): React.JSX.Element {
  const config = {
    Healthy: {
      icon: CheckCircle2,
      color: "text-emerald-400",
      bg: "bg-emerald-400/10",
    },
    Degraded: {
      icon: AlertTriangle,
      color: "text-amber-400",
      bg: "bg-amber-400/10",
    },
    Cooldown: {
      icon: Clock,
      color: "text-sky-400",
      bg: "bg-sky-400/10",
    },
    Unavailable: {
      icon: XCircle,
      color: "text-red-400",
      bg: "bg-red-400/10",
    },
  }[status] ?? {
    icon: Activity,
    color: "text-slate-400",
    bg: "bg-slate-400/10",
  };

  const Icon = config.icon;

  return (
    <div className="flex items-center gap-3 rounded-lg bg-slate-900/50 px-4 py-3">
      <div className={`rounded-full p-1.5 ${config.bg}`}>
        <Icon className={`h-3.5 w-3.5 ${config.color}`} />
      </div>
      <div>
        <p className="text-xs text-slate-400">{label}</p>
        <p className="text-lg font-semibold">{count}</p>
      </div>
    </div>
  );
}

export default function Dashboard(): React.JSX.Element {
  const { t } = useTranslation();
  const [health, setHealth] = useState<HealthOverview | null>(null);
  const [realtime, setRealtime] = useState<RealtimeCost | null>(null);
  const [proxy, setProxy] = useState<ProxyStatus | null>(null);
  const [_costLoading, setCostLoading] = useState(false);

  // Initial health + proxy fetch
  useEffect(() => {
    getHealthStatus()
      .then(setHealth)
      .catch(() => { /* backend not connected yet */ });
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

  // Poll realtime cost every 30s
  useEffect(() => {
    const fetch = async (): Promise<void> => {
      try {
        const cost = await getRealtimeCost("");
        setRealtime(cost);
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

  const healths = health ?? {
    healthy: 0,
    degraded: 0,
    cooldown: 0,
    unavailable: 0,
    total: 0,
  };

  const cost = realtime ?? {
    sessionCost: 0,
    todayCost: 0,
    monthCost: 0,
  };

  const formatCost = (c: unknown): string => `$${Number(c ?? 0).toFixed(2)}`;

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

      {/* Health Overview */}
      <section>
        <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
          {t("dashboard.channelHealth")}
        </h3>
        <div className="grid grid-cols-4 gap-3">
          <HealthCard status="Healthy" count={healths.healthy} label={t("dashboard.healthy")} />
          <HealthCard status="Degraded" count={healths.degraded} label={t("dashboard.degraded")} />
          <HealthCard status="Cooldown" count={healths.cooldown} label={t("dashboard.cooldown")} />
          <HealthCard status="Unavailable" count={healths.unavailable} label={t("dashboard.unavailable")} />
        </div>
      </section>

      {/* Realtime Cost */}
      <section>
        <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
          {t("dashboard.realtimeCost")}
        </h3>
        <div className="grid grid-cols-3 gap-3">
          <StatCard
            title={t("dashboard.session")}
            value={formatCost(cost.sessionCost)}
            subtitle={t("dashboard.lastTwoHours")}
            icon={Zap}
            trend="neutral"
          />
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
        </div>
      </section>
    </div>
  );
}
