import { useTranslation } from "react-i18next";
import { useState } from "react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  Server,
  DollarSign,
  Zap,
} from "lucide-react";
import {
  getRealtimeCost,
  getProxyStatus,
  startProxy,
  stopProxy,
  getProjectReport,
  getCompressionSavings,
  getCostTrend,
} from "../invoke";
import type { TrendPoint } from "../invoke";
import { queryKeys } from "../hooks/queryKeys";
import InviteEntry from "../components/InviteEntry";
import RouteTopologySection from "../components/topology/RouteTopologySection";
import { Button } from "../components/ui/button";
import { Card, CardContent } from "../components/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../components/ui/select";
import { LineChart, Line, XAxis, YAxis, Tooltip, ResponsiveContainer } from "recharts";

function formatCost(c: unknown): string {
  return `$${Number(c ?? 0).toFixed(2)}`;
}

function formatTokens(n: unknown): string {
  const v = Number(n ?? 0);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}K`;
  return String(v);
}

export default function Dashboard(): React.JSX.Element {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [trendDays, setTrendDays] = useState(7);

  // ── Queries ──────────────────────────────────────────────────────────

  const { data: proxy = null } = useQuery({
    queryKey: queryKeys.proxy.status,
    queryFn: () => getProxyStatus().catch(() => null),
    refetchInterval: 10_000,
  });

  const { data: dashboardData } = useQuery({
    queryKey: queryKeys.dashboard.overview,
    queryFn: async () => {
      const [cost, report, savings] = await Promise.all([
        getRealtimeCost(""),
        getProjectReport("", 1),
        getCompressionSavings("", 1),
      ]);
      return { cost, report, savings };
    },
    refetchInterval: 30_000,
  });

  const { data: costTrendData = [] } = useQuery({
    queryKey: queryKeys.dashboard.costTrend(trendDays),
    queryFn: () => getCostTrend("", trendDays, "daily"),
  });

  // ── Mutations ────────────────────────────────────────────────────────

  const toggleProxy = useMutation({
    mutationFn: async () => {
      if (proxy?.running) {
        await stopProxy();
      } else {
        await startProxy();
      }
      return getProxyStatus();
    },
    onSuccess: (status) => {
      qc.setQueryData(queryKeys.proxy.status, status);
    },
  });

  // ── Derived data ─────────────────────────────────────────────────────

  const cost = dashboardData?.cost ?? {
    sessionCost: 0,
    todayCost: 0,
    monthCost: 0,
  };
  const todayRequests = dashboardData?.report.totalRequests ?? 0;
  const todaySavedTokens = dashboardData?.savings.totalSavedTokens ?? 0;

  // ── Render ───────────────────────────────────────────────────────────

  return (
    <div className="space-y-6">
      {/* Proxy Status */}
      <Card>
        <CardContent className="flex items-center gap-3 py-3">
          <span
            className={`inline-block h-2 w-2 rounded-full ${
              proxy === null
                ? "bg-muted-foreground"
                : proxy.running
                  ? "bg-emerald-500"
                  : "bg-red-500"
            }`}
          />
          <span className="text-sm text-muted-foreground">
            {proxy === null
              ? t("agents.proxyUnknown")
              : proxy.running
                ? t("agents.proxyRunning")
                : t("agents.proxyStopped")}
          </span>
          <Button
            onClick={() => toggleProxy.mutate()}
            disabled={toggleProxy.isPending}
            variant={proxy?.running ? "destructive" : "default"}
            size="sm"
            className="ml-auto"
          >
            {toggleProxy.isPending
              ? "..."
              : proxy?.running
                ? "Stop"
                : "Start"}
          </Button>
        </CardContent>
      </Card>

      {/* Health Cards */}
      {proxy?.running && (
        <div className="grid grid-cols-2 gap-3">
          <Card>
            <CardContent className="py-3">
              <p className="text-xs text-muted-foreground">
                {t("dashboard.totalChannels")}
              </p>
              <p className="text-2xl font-bold">
                {proxy.totalChannels ?? "--"}
              </p>
            </CardContent>
          </Card>
          <Card className="border-emerald-500/20 bg-emerald-500/5">
            <CardContent className="py-3">
              <p className="text-xs text-muted-foreground">
                {t("dashboard.healthyChannels")}
              </p>
              <p className="text-2xl font-bold text-emerald-400">
                {proxy.healthyChannels ?? "--"}
              </p>
            </CardContent>
          </Card>
        </div>
      )}

      {/* Realtime Cost */}
      <section>
        <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          {t("dashboard.realtimeCost")}
        </h3>
        <div className="grid grid-cols-4 gap-3">
          <Card>
            <CardContent className="pt-5">
              <div className="flex items-start justify-between">
                <div className="space-y-1">
                  <p className="text-xs font-medium text-muted-foreground">
                    {t("dashboard.todayCost")}
                  </p>
                  <p className="text-2xl font-bold tracking-tight">
                    {formatCost(cost.todayCost)}
                  </p>
                </div>
                <div className="rounded-lg bg-muted p-2">
                  <DollarSign className="h-4 w-4 text-muted-foreground" />
                </div>
              </div>
              <p className="mt-3 text-xs text-muted-foreground">
                {t("dashboard.utcToday")}
              </p>
            </CardContent>
          </Card>
          <Card>
            <CardContent className="pt-5">
              <div className="flex items-start justify-between">
                <div className="space-y-1">
                  <p className="text-xs font-medium text-muted-foreground">
                    {t("dashboard.monthCost")}
                  </p>
                  <p className="text-2xl font-bold tracking-tight">
                    {formatCost(cost.monthCost)}
                  </p>
                </div>
                <div className="rounded-lg bg-muted p-2">
                  <Server className="h-4 w-4 text-muted-foreground" />
                </div>
              </div>
              <p className="mt-3 text-xs text-muted-foreground">
                {t("dashboard.currentBillingPeriod")}
              </p>
            </CardContent>
          </Card>
          <Card>
            <CardContent className="pt-5">
              <div className="flex items-start justify-between">
                <div className="space-y-1">
                  <p className="text-xs font-medium text-muted-foreground">
                    {t("dashboard.todayRequests")}
                  </p>
                  <p className="text-2xl font-bold tracking-tight">
                    {String(todayRequests)}
                  </p>
                </div>
                <div className="rounded-lg bg-muted p-2">
                  <Activity className="h-4 w-4 text-muted-foreground" />
                </div>
              </div>
              <p className="mt-3 text-xs text-muted-foreground" />
            </CardContent>
          </Card>
          <Card>
            <CardContent className="pt-5">
              <div className="flex items-start justify-between">
                <div className="space-y-1">
                  <p className="text-xs font-medium text-muted-foreground">
                    {t("dashboard.tokensSaved")}
                  </p>
                  <p className="text-2xl font-bold tracking-tight">
                    {formatTokens(todaySavedTokens)}
                  </p>
                </div>
                <div className="rounded-lg bg-muted p-2">
                  <Zap className="h-4 w-4 text-muted-foreground" />
                </div>
              </div>
              <p className="mt-3 text-xs text-muted-foreground" />
            </CardContent>
          </Card>
        </div>
        <p className="mt-2 text-[11px] text-muted-foreground">
          💡 {t("dashboard.costDisclaimer")}
        </p>
      </section>

      {/* Trend Charts */}
      <section>
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
            趋势图表
          </h3>
          <Select
            value={String(trendDays)}
            onValueChange={(v) => setTrendDays(Number(v))}
          >
            <SelectTrigger className="w-[140px]" size="sm">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="1">今天</SelectItem>
              <SelectItem value="7">最近 7 天</SelectItem>
              <SelectItem value="30">最近 30 天</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {/* Cost Trend */}
          <Card>
            <CardContent className="pt-4">
              <h4 className="mb-3 text-xs font-medium text-muted-foreground">
                成本趋势 ($)
              </h4>
              <div className="h-48">
                <ResponsiveContainer width="100%" height="100%">
                  <LineChart
                    data={costTrendData.map((t: TrendPoint) => {
                      const d = new Date(t.ts);
                      return {
                        label: `${d.getMonth() + 1}/${d.getDate()}`,
                        cost: Number(t.cost),
                        tokens: Number(t.tokens),
                      };
                    })}
                  >
                    <XAxis
                      dataKey="label"
                      tick={{ fontSize: 12, fontWeight: 500, fill: "#64748b" }}
                      axisLine={{ stroke: "#94a3b8" }}
                      tickLine={false}
                    />
                    <YAxis
                      tick={{ fontSize: 12, fontWeight: 500, fill: "#64748b" }}
                      axisLine={{ stroke: "#94a3b8" }}
                      tickLine={false}
                      tickFormatter={(v: number) => `$${v.toFixed(2)}`}
                      width={60}
                    />
                    <Tooltip
                      contentStyle={{
                        background: "hsl(var(--card))",
                        border: "1px solid #94a3b8",
                        borderRadius: 8,
                        fontSize: 12,
                        color: "hsl(var(--card-foreground))",
                      }}
                      formatter={(v: number) => [
                        `$${Number(v).toFixed(4)}`,
                        "Cost",
                      ]}
                    />
                    <Line
                      type="monotone"
                      dataKey="cost"
                      stroke="#3b82f6"
                      strokeWidth={2}
                      dot={{ r: 3, fill: "#3b82f6", strokeWidth: 0 }}
                      activeDot={{ r: 5, fill: "#3b82f6", strokeWidth: 0 }}
                    />
                  </LineChart>
                </ResponsiveContainer>
              </div>
            </CardContent>
          </Card>
          {/* Token Trend */}
          <Card>
            <CardContent className="pt-4">
              <h4 className="mb-3 text-xs font-medium text-muted-foreground">
                Token 趋势
              </h4>
              <div className="h-48">
                <ResponsiveContainer width="100%" height="100%">
                  <LineChart
                    data={costTrendData.map((t: TrendPoint) => {
                      const d = new Date(t.ts);
                      return {
                        label: `${d.getMonth() + 1}/${d.getDate()}`,
                        tokens: Number(t.tokens),
                      };
                    })}
                  >
                    <XAxis
                      dataKey="label"
                      tick={{ fontSize: 12, fontWeight: 500, fill: "#64748b" }}
                      axisLine={{ stroke: "#94a3b8" }}
                      tickLine={false}
                    />
                    <YAxis
                      tick={{ fontSize: 12, fontWeight: 500, fill: "#64748b" }}
                      axisLine={{ stroke: "#94a3b8" }}
                      tickLine={false}
                      tickFormatter={(v: number) =>
                        v >= 1_000_000
                          ? `${(v / 1_000_000).toFixed(1)}M`
                          : v >= 1_000
                            ? `${(v / 1_000).toFixed(1)}K`
                            : String(v)
                      }
                      width={60}
                    />
                    <Tooltip
                      contentStyle={{
                        background: "hsl(var(--card))",
                        border: "1px solid #94a3b8",
                        borderRadius: 8,
                        fontSize: 12,
                        color: "hsl(var(--card-foreground))",
                      }}
                      formatter={(v: number) => {
                        const n = Number(v);
                        return [
                          n >= 1_000_000
                            ? `${(n / 1_000_000).toFixed(2)}M`
                            : n >= 1_000
                              ? `${(n / 1_000).toFixed(1)}K`
                              : n.toLocaleString(),
                          "Tokens",
                        ];
                      }}
                    />
                    <Line
                      type="monotone"
                      dataKey="tokens"
                      stroke="#10b981"
                      strokeWidth={2}
                      dot={{ r: 3, fill: "#10b981", strokeWidth: 0 }}
                      activeDot={{ r: 5, fill: "#10b981", strokeWidth: 0 }}
                    />
                  </LineChart>
                </ResponsiveContainer>
              </div>
            </CardContent>
          </Card>
        </div>
      </section>

      {/* Model Route Topology */}
      <RouteTopologySection />

      <InviteEntry variant="dashboard-card" />
    </div>
  );
}
