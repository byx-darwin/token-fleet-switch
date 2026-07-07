import { useTranslation } from "react-i18next";
import { useState, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  DollarSign,
  PieChart,
  Zap,
  FileJson,
  FileText,
  Terminal,
  ChevronRight,
  X,
  RefreshCw,
} from "lucide-react";
import {
  getProjectReport,
  getCompressionSavings,
  getModelCostRecords,
  listProjects,
  getCostTrend,
} from "../invoke";
import type { ProjectReport, CompressionSavingsReport } from "../invoke";
import { LineChart, Line, XAxis, YAxis, Tooltip, ResponsiveContainer } from "recharts";
import { buildHourlyChartData } from "./chartUtils";
import { queryKeys } from "../hooks/queryKeys";
import { Button } from "../components/ui/button";
import { Card, CardContent } from "../components/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../components/ui/select";
import {
  Table,
  TableHeader,
  TableBody,
  TableHead,
  TableRow,
  TableCell,
} from "../components/ui/table";
import { Spinner } from "../components/Spinner";

function formatCost(c: unknown): string {
  return `$${Number(c ?? 0).toFixed(4)}`;
}

function formatTokens(n: unknown): string {
  const v = Number(n ?? 0);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}K`;
  return v.toString();
}

function displayName(name: string): string {
  return name || "--";
}

const TIME_RANGES = [
  { key: "today", days: 1 },
  { key: "yesterday", days: 2 },
  { key: "last3Days", days: 3 },
  { key: "last7Days", days: 7 },
  { key: "last30Days", days: 30 },
  { key: "last90Days", days: 90 },
] as const;

const DEFAULT_SAVINGS: CompressionSavingsReport = {
  schemaSavedTokens: 0,
  responseSavedTokens: 0,
  rtkSavedTokens: 0,
  totalSavedTokens: 0,
  totalSavedCost: 0,
};

const DEFAULT_REPORT: ProjectReport = {
  totalCost: 0,
  byModel: [],
  channelRatio: { subscription: 0, metered: 0, subscriptionPct: 0 },
  trend: [],
  totalRequests: 0,
  avgCostPerRequest: 0,
};

export default function CostPage(): React.JSX.Element {
  const { t } = useTranslation();

  const [selectedProject, setSelectedProject] = useState<string>("");
  const [selectedDays, setSelectedDays] = useState(30);
  const [selectedModel, setSelectedModel] = useState<string | null>(null);

  // ── Queries ────────────────────────────────────────────────────────────

  const { data: projects = [] } = useQuery({
    queryKey: queryKeys.cost.projects,
    queryFn: () => listProjects().then((p) => p.sort()),
  });

  const { data: report, isLoading: reportLoading } = useQuery({
    queryKey: queryKeys.cost.report(selectedProject, selectedDays),
    queryFn: () => getProjectReport(selectedProject, selectedDays),
  });

  const { data: savings } = useQuery({
    queryKey: queryKeys.cost.savings(selectedProject, selectedDays),
    queryFn: () => getCompressionSavings(selectedProject, selectedDays),
  });

  const {
    data: todayTrend = [],
    isLoading: trendLoading,
    refetch: refetchTrend,
  } = useQuery({
    queryKey: queryKeys.cost.trend(selectedProject, 1),
    queryFn: () => getCostTrend(selectedProject, 1),
  });

  const { data: modelRecords = [], isLoading: loadingDetail } = useQuery({
    queryKey: queryKeys.cost.modelRecords(
      selectedProject,
      selectedModel ?? "",
      selectedDays,
    ),
    queryFn: () =>
      getModelCostRecords(selectedProject, selectedModel!, selectedDays).then(
        (records) =>
          records.sort(
            (a, b) =>
              new Date(b.timestamp).getTime() -
              new Date(a.timestamp).getTime(),
          ),
      ),
    enabled: selectedProject !== "" && selectedModel !== null,
  });

  // ── Memoized chart data ────────────────────────────────────────────────

  const todayChartData = useMemo(
    () => buildHourlyChartData(todayTrend, 1),
    [todayTrend],
  );

  // ── Derived values ─────────────────────────────────────────────────────

  const showLoading = reportLoading && !report;

  const r = report ?? DEFAULT_REPORT;
  const s = savings ?? DEFAULT_SAVINGS;

  function handleSelectModel(modelName: string): void {
    if (selectedProject === "") return;
    setSelectedModel((prev) => (prev === modelName ? null : modelName));
  }

  // ── Render ─────────────────────────────────────────────────────────────

  return (
    <div className="space-y-6">
      {/* Controls: Time Range + Project Selector */}
      <div className="flex items-center justify-between">
        <Select
          value={String(selectedDays)}
          onValueChange={(v) => setSelectedDays(Number(v))}
        >
          <SelectTrigger className="w-[160px]">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {TIME_RANGES.map((tr) => (
              <SelectItem key={tr.days} value={String(tr.days)}>
                {t(`cost.timeRanges.${tr.key}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>

        <Select
          value={selectedProject}
          onValueChange={setSelectedProject}
        >
          <SelectTrigger className="w-[220px]">
            <SelectValue placeholder={t("cost.allProjects")} />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="">{t("cost.allProjects")}</SelectItem>
            {projects
              .filter((p) => p !== "")
              .sort()
              .map((p) => (
                <SelectItem key={p} value={p}>
                  {p}
                </SelectItem>
              ))}
          </SelectContent>
        </Select>
      </div>

      {showLoading ? (
        <div className="flex items-center justify-center py-16">
          <Spinner />
        </div>
      ) : (
        <div className="space-y-6">
          {/* Summary Cards */}
          <div className="grid grid-cols-3 gap-3">
            <Card>
              <CardContent className="pt-5">
                <div className="flex items-center gap-2 text-xs text-muted-foreground">
                  <DollarSign className="h-3.5 w-3.5" />
                  {t("cost.totalCost")}
                </div>
                <p className="mt-2 text-2xl font-bold tracking-tight">
                  {formatCost(r.totalCost)}
                </p>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="pt-5">
                <div className="flex items-center gap-2 text-xs text-muted-foreground">
                  <PieChart className="h-3.5 w-3.5" />
                  {t("cost.totalRequests")}
                </div>
                <p className="mt-2 text-2xl font-bold tracking-tight">
                  {r.totalRequests ?? 0}
                </p>
                <p className="text-xs text-muted-foreground">
                  {t("cost.avgCost")} {formatCost(r.avgCostPerRequest ?? 0)}
                </p>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="pt-5">
                <div className="flex items-center gap-2 text-xs text-muted-foreground">
                  <Zap className="h-3.5 w-3.5" />
                  {t("cost.tokensSaved")}
                </div>
                <p className="mt-2 text-2xl font-bold tracking-tight">
                  {formatTokens(s.totalSavedTokens)}
                </p>
                <p className="text-xs text-emerald-400">
                  {t("cost.estSavings")} {formatCost(s.totalSavedCost)}
                </p>
              </CardContent>
            </Card>
          </div>

          <p className="text-[11px] text-muted-foreground">
            💡 {t("cost.disclaimer")}
          </p>

          {/* By Model / By Project Breakdown */}
          <section>
            <div className="rounded-xl border bg-card/60 overflow-hidden">
              {r.byModel.length === 0 ? (
                <div className="px-4 py-8 text-center text-sm text-muted-foreground">
                  {t("cost.noCostData")}
                </div>
              ) : (
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead>{t("cost.model")}</TableHead>
                      <TableHead className="text-right">
                        {t("cost.costColumn")}
                      </TableHead>
                      <TableHead className="text-right">
                        {t("cost.inputTokens")}
                      </TableHead>
                      <TableHead className="text-right">
                        {t("cost.outputTokens")}
                      </TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {r.byModel.map((m) => (
                      <TableRow
                        key={m.model}
                        className={
                          selectedProject !== "" ? "cursor-pointer" : ""
                        }
                        data-state={
                          selectedModel === m.model ? "selected" : undefined
                        }
                        onClick={() => handleSelectModel(m.model)}
                      >
                        <TableCell className="font-mono text-xs">
                          <div className="flex items-center gap-1.5">
                            {selectedProject !== "" && (
                              <ChevronRight
                                className={`h-3 w-3 transition-transform ${
                                  selectedModel === m.model ? "rotate-90" : ""
                                } text-muted-foreground`}
                              />
                            )}
                            {displayName(m.model)}
                          </div>
                        </TableCell>
                        <TableCell className="text-right tabular-nums">
                          {formatCost(m.cost)}
                        </TableCell>
                        <TableCell className="text-right tabular-nums text-muted-foreground">
                          {formatTokens(m.inputTokens)}
                        </TableCell>
                        <TableCell className="text-right tabular-nums text-muted-foreground">
                          {formatTokens(m.outputTokens)}
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              )}
            </div>
          </section>

          {/* Model Detail Panel — only for specific project, not All Projects */}
          {selectedProject !== "" && selectedModel !== null && (
            <section>
              <div className="mb-3 flex items-center gap-2">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  {t("cost.modelDetails")}
                </h3>
                <span className="rounded bg-muted px-2 py-0.5 font-mono text-xs">
                  {displayName(selectedModel)}
                </span>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  onClick={() => setSelectedModel(null)}
                  className="ml-auto"
                  aria-label="Close detail panel"
                >
                  <X className="h-3.5 w-3.5" />
                </Button>
              </div>
              <div className="rounded-xl border bg-card/60 overflow-hidden">
                {loadingDetail ? (
                  <div className="flex items-center justify-center py-8">
                    <Spinner />
                  </div>
                ) : modelRecords.length === 0 ? (
                  <div className="px-4 py-8 text-center text-sm text-muted-foreground">
                    {t("cost.noRequestLogs")}
                  </div>
                ) : (
                  <>
                    {/* Summary bar */}
                    <div className="flex gap-4 border-b bg-muted/30 px-4 py-3 text-xs">
                      <span className="text-muted-foreground">
                        {modelRecords.length} {t("cost.requests")}
                      </span>
                      <span className="text-muted-foreground">
                        {t("cost.totalCost")}:{" "}
                        {formatCost(
                          modelRecords.reduce((sum, rec) => sum + rec.cost, 0),
                        )}
                      </span>
                      <span className="text-muted-foreground">
                        {t("cost.inputTokens")}:{" "}
                        {formatTokens(
                          modelRecords.reduce(
                            (sum, rec) => sum + rec.inputTokens,
                            0,
                          ),
                        )}
                      </span>
                      <span className="text-muted-foreground">
                        {t("cost.outputTokens")}:{" "}
                        {formatTokens(
                          modelRecords.reduce(
                            (sum, rec) => sum + rec.outputTokens,
                            0,
                          ),
                        )}
                      </span>
                      <span className="text-emerald-400">
                        {t("cost.saved")}:{" "}
                        {formatTokens(
                          modelRecords.reduce(
                            (sum, rec) =>
                              sum +
                              rec.schemaSavedTokens +
                              rec.responseSavedTokens +
                              rec.rtkSavedTokens,
                            0,
                          ),
                        )}
                      </span>
                    </div>
                    {/* Request log table */}
                    <Table>
                      <TableHeader>
                        <TableRow>
                          <TableHead>{t("cost.timestamp")}</TableHead>
                          <TableHead>{t("cost.channel")}</TableHead>
                          <TableHead className="text-right">
                            {t("cost.inputTokens")}
                          </TableHead>
                          <TableHead className="text-right">
                            {t("cost.outputTokens")}
                          </TableHead>
                          <TableHead className="text-right text-blue-400">
                            {t("cost.schema")}
                          </TableHead>
                          <TableHead className="text-right text-violet-400">
                            {t("cost.resp")}
                          </TableHead>
                          <TableHead className="text-right text-emerald-400">
                            {t("cost.rtk")}
                          </TableHead>
                          <TableHead className="text-right">
                            {t("cost.costColumn")}
                          </TableHead>
                        </TableRow>
                      </TableHeader>
                      <TableBody>
                        {modelRecords.map((rec) => (
                          <TableRow key={rec.id}>
                            <TableCell className="text-xs text-muted-foreground tabular-nums">
                              {new Date(rec.timestamp).toLocaleString()}
                            </TableCell>
                            <TableCell>
                              <span className="rounded bg-muted px-1.5 py-0.5 font-mono text-xs">
                                {rec.channelId}
                              </span>
                            </TableCell>
                            <TableCell
                              className="text-right tabular-nums text-muted-foreground"
                              title={t("cost.beforeAfterTitle")}
                            >
                              {formatTokens(
                                rec.beforeTokens || rec.inputTokens,
                              )}
                            </TableCell>
                            <TableCell
                              className="text-right tabular-nums text-muted-foreground"
                              title={t("cost.afterTitle")}
                            >
                              {formatTokens(rec.outputTokens)}
                            </TableCell>
                            <TableCell className="text-right tabular-nums text-blue-400">
                              {formatTokens(rec.schemaSavedTokens)}
                            </TableCell>
                            <TableCell className="text-right tabular-nums text-violet-400">
                              {formatTokens(rec.responseSavedTokens)}
                            </TableCell>
                            <TableCell className="text-right tabular-nums text-emerald-400">
                              {formatTokens(rec.rtkSavedTokens)}
                            </TableCell>
                            <TableCell className="text-right tabular-nums font-medium">
                              {formatCost(rec.cost)}
                            </TableCell>
                          </TableRow>
                        ))}
                      </TableBody>
                    </Table>
                  </>
                )}
              </div>
            </section>
          )}

          {/* Compression Savings */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              {t("cost.compressionSavings")}
            </h3>
            <div className="grid grid-cols-3 gap-3">
              <Card>
                <CardContent className="flex items-center gap-3 py-3">
                  <div className="rounded-full bg-blue-400/10 p-2">
                    <FileJson className="h-3.5 w-3.5 text-blue-400" />
                  </div>
                  <div>
                    <p className="text-xs text-muted-foreground">
                      {t("cost.schemaCompression")}
                    </p>
                    <p className="text-sm font-semibold tabular-nums">
                      {formatTokens(s.schemaSavedTokens)}
                    </p>
                  </div>
                </CardContent>
              </Card>
              <Card>
                <CardContent className="flex items-center gap-3 py-3">
                  <div className="rounded-full bg-violet-400/10 p-2">
                    <FileText className="h-3.5 w-3.5 text-violet-400" />
                  </div>
                  <div>
                    <p className="text-xs text-muted-foreground">
                      {t("cost.responseCompression")}
                    </p>
                    <p className="text-sm font-semibold tabular-nums">
                      {formatTokens(s.responseSavedTokens)}
                    </p>
                  </div>
                </CardContent>
              </Card>
              <Card>
                <CardContent className="flex items-center gap-3 py-3">
                  <div className="rounded-full bg-emerald-400/10 p-2">
                    <Terminal className="h-3.5 w-3.5 text-emerald-400" />
                  </div>
                  <div>
                    <p className="text-xs text-muted-foreground">
                      {t("cost.rtkRewriting")}
                    </p>
                    <p className="text-sm font-semibold tabular-nums">
                      {formatTokens(s.rtkSavedTokens)}
                    </p>
                  </div>
                </CardContent>
              </Card>
            </div>
          </section>

          {/* Hourly Trend — always today, independent of time range selector */}
          <section>
            <div className="mb-3 flex items-center gap-2">
              <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                今天小时趋势
              </h3>
              <Button
                variant="ghost"
                size="icon-xs"
                onClick={() => refetchTrend()}
                disabled={trendLoading}
                className="ml-auto"
                title="刷新"
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${trendLoading ? "animate-spin" : ""}`}
                />
              </Button>
            </div>
            <div className="rounded-xl border bg-card/60 p-6">
              <div className="h-48">
                <ResponsiveContainer width="100%" height="100%">
                  <LineChart data={todayChartData}>
                    <XAxis
                      dataKey="hour"
                      tick={{ fontSize: 10, fill: "#94a3b8" }}
                      axisLine={{ stroke: "#334155" }}
                      tickLine={false}
                      interval={3}
                    />
                    <YAxis
                      tick={{ fontSize: 10, fill: "#94a3b8" }}
                      axisLine={{ stroke: "#334155" }}
                      tickLine={false}
                      tickFormatter={(v: number) => `$${v.toFixed(2)}`}
                      width={60}
                    />
                    <Tooltip
                      contentStyle={{
                        background: "#1e293b",
                        border: "1px solid #334155",
                        borderRadius: "8px",
                        fontSize: "12px",
                        color: "#e2e8f0",
                      }}
                      formatter={(value: number) => [
                        `$${Number(value).toFixed(4)}`,
                        "Cost",
                      ]}
                    />
                    <Line
                      type="monotone"
                      dataKey="cost"
                      stroke="#3b82f6"
                      strokeWidth={2}
                      dot={{ r: 2, fill: "#3b82f6" }}
                      activeDot={{ r: 4, fill: "#60a5fa" }}
                      connectNulls={false}
                    />
                  </LineChart>
                </ResponsiveContainer>
              </div>
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
