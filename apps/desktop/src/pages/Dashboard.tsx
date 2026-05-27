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
import { getHealthOverview, getSystemInfo, getRealtimeCost } from "../invoke";
import type { HealthOverview, SystemInfo, RealtimeCost } from "../invoke";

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
}) {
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

function HealthCard({ status, count, label }: { status: string; count: number; label: string }) {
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

export default function Dashboard() {
  const { t } = useTranslation();
  const [health, setHealth] = useState<HealthOverview | null>(null);
  const [sysInfo, setSysInfo] = useState<SystemInfo | null>(null);
  const [realtime, setRealtime] = useState<RealtimeCost | null>(null);

  useEffect(() => {
    getHealthOverview()
      .then(setHealth)
      .catch(() => {
        /* backend not connected yet */
      });
    getSystemInfo()
      .then(setSysInfo)
      .catch(() => {
        /* backend not connected yet */
      });
    getRealtimeCost("")
      .then(setRealtime)
      .catch(() => {
        /* backend not connected yet */
      });
  }, []);

  const healths = health ?? {
    healthy: 0,
    degraded: 0,
    cooldown: 0,
    unavailable: 0,
    total: 0,
  };

  const info = sysInfo ?? {
    version: "0.1.0",
    platform: "loading...",
    uptimeSecs: 0,
    channelCount: 0,
    agentCount: 0,
  };

  const cost = realtime ?? {
    sessionCost: 0,
    todayCost: 0,
    monthCost: 0,
  };

  const formatCost = (c: unknown) => `$${Number(c ?? 0).toFixed(2)}`;

  return (
    <div className="space-y-6">
      {/* Page Title */}
      <div>
        <h2 className="text-lg font-semibold">{t("dashboard.title")}</h2>
        <p className="text-sm text-slate-400">
          {t("dashboard.subtitle")}
        </p>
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

      {/* System Info */}
      <section>
        <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
          {t("dashboard.system")}
        </h3>
        <div className="grid grid-cols-2 gap-3">
          <div className="rounded-lg border border-slate-800 bg-slate-900/50 p-4">
            <p className="text-xs text-slate-400">{t("dashboard.version")}</p>
            <p className="text-sm font-mono">{info.version}</p>
          </div>
          <div className="rounded-lg border border-slate-800 bg-slate-900/50 p-4">
            <p className="text-xs text-slate-400">{t("dashboard.platform")}</p>
            <p className="text-sm font-mono">{info.platform}</p>
          </div>
          <div className="rounded-lg border border-slate-800 bg-slate-900/50 p-4">
            <p className="text-xs text-slate-400">{t("dashboard.channels")}</p>
            <p className="text-sm font-mono">{info.channelCount}</p>
          </div>
          <div className="rounded-lg border border-slate-800 bg-slate-900/50 p-4">
            <p className="text-xs text-slate-400">{t("dashboard.agentsConfigured")}</p>
            <p className="text-sm font-mono">{info.agentCount}</p>
          </div>
        </div>
      </section>
    </div>
  );
}
