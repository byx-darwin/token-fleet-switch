import { useTranslation } from "react-i18next";
import { useEffect, useState } from "react";
import {
  DollarSign,
  TrendingUp,
  PieChart,
  Zap,
  FileJson,
  FileText,
  Terminal,
} from "lucide-react";
import { listProjects, getProjectReport, getCompressionSavings } from "../invoke";
import type { ProjectReport, CompressionSavingsReport } from "../invoke";

function formatCost(c: unknown): string {
  return `$${Number(c ?? 0).toFixed(4)}`;
}

function formatTokens(n: unknown): string {
  const v = Number(n ?? 0);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}K`;
  return v.toString();
}

export default function CostPage() {
  const { t } = useTranslation();
  const [projects, setProjects] = useState<string[]>([]);
  const [selectedProject, setSelectedProject] = useState<string>("");
  const [report, setReport] = useState<ProjectReport | null>(null);
  const [savings, setSavings] = useState<CompressionSavingsReport | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    listProjects()
      .then((p) => {
        setProjects(p);
        if (p.length > 0) setSelectedProject(p[0]);
      })
      .catch(() => {
        /* backend not yet connected */
      });
  }, []);

  useEffect(() => {
    if (!selectedProject) return;

    setLoading(true);
    const end = new Date().toISOString();
    const start = new Date(
      Date.now() - 30 * 24 * 60 * 60 * 1000,
    ).toISOString();
    const range = { start, end };

    Promise.all([
      getProjectReport(selectedProject, range),
      getCompressionSavings(selectedProject, range),
    ])
      .then(([r, s]) => {
        setReport(r);
        setSavings(s);
      })
      .catch(() => {
        /* backend not connected */
      })
      .finally(() => setLoading(false));
  }, [selectedProject]);

  const s = savings ?? {
    schemaSavedTokens: 0,
    responseSavedTokens: 0,
    rtkSavedTokens: 0,
    totalSavedTokens: 0,
    totalSavedCost: 0,
  };

  const r = report ?? {
    totalCost: 0,
    byModel: [],
    channelRatio: { subscription: 0, metered: 0, subscriptionPct: 0 },
    trend: [],
  };

  return (
    <div className="space-y-6">
      {/* Page Title */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold">{t("cost.title")}</h2>
          <p className="text-sm text-slate-400">
            {t("cost.subtitle")}
          </p>
        </div>

        {/* Project Selector */}
        <select
          value={selectedProject}
          onChange={(e) => setSelectedProject(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-200 focus:border-brand-500 focus:outline-none focus:ring-1 focus:ring-brand-500"
        >
          {projects.length === 0 ? (
            <option value="">{t("cost.noProjects")}</option>
          ) : (
            projects.map((p) => (
              <option key={p} value={p}>
                {p}
              </option>
            ))
          )}
        </select>
      </div>

      {loading ? (
        <div className="flex items-center justify-center py-16">
          <TrendingUp className="h-5 w-5 animate-pulse text-slate-400" />
        </div>
      ) : (
        <div className="space-y-6">
          {/* Summary Cards */}
          <div className="grid grid-cols-3 gap-3">
            <div className="rounded-xl border border-slate-800 bg-slate-900/80 p-5">
              <div className="flex items-center gap-2 text-xs text-slate-400">
                <DollarSign className="h-3.5 w-3.5" />
                {t("cost.totalCost")}
              </div>
              <p className="mt-2 text-2xl font-bold tracking-tight">
                {formatCost(r.totalCost)}
              </p>
            </div>
            <div className="rounded-xl border border-slate-800 bg-slate-900/80 p-5">
              <div className="flex items-center gap-2 text-xs text-slate-400">
                <PieChart className="h-3.5 w-3.5" />
                {t("cost.subscriptionRatio")}
              </div>
              <p className="mt-2 text-2xl font-bold tracking-tight">
                {Number(r.channelRatio.subscriptionPct ?? 0).toFixed(0)}%
              </p>
              <p className="text-xs text-slate-500">
                {formatCost(r.channelRatio.subscription)} {t("cost.sub")} /{" "}
                {formatCost(r.channelRatio.metered)} {t("cost.metered")}
              </p>
            </div>
            <div className="rounded-xl border border-slate-800 bg-slate-900/80 p-5">
              <div className="flex items-center gap-2 text-xs text-slate-400">
                <Zap className="h-3.5 w-3.5" />
                {t("cost.tokensSaved")}
              </div>
              <p className="mt-2 text-2xl font-bold tracking-tight">
                {formatTokens(s.totalSavedTokens)}
              </p>
              <p className="text-xs text-emerald-400">
                {t("cost.estSavings")} {formatCost(s.totalSavedCost)}
              </p>
            </div>
          </div>

          {/* By Model Breakdown */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("cost.byModel")}
            </h3>
            <div className="rounded-xl border border-slate-800 bg-slate-900/60 overflow-hidden">
              {r.byModel.length === 0 ? (
                <div className="px-4 py-8 text-center text-sm text-slate-500">
                  {t("cost.noCostData")}
                </div>
              ) : (
                <table className="w-full text-sm">
                  <thead>
                    <tr className="border-b border-slate-800 text-xs text-slate-400">
                      <th className="px-4 py-3 text-left font-medium">{t("cost.model")}</th>
                      <th className="px-4 py-3 text-right font-medium">{t("cost.costColumn")}</th>
                      <th className="px-4 py-3 text-right font-medium">
                        {t("cost.inputTokens")}
                      </th>
                      <th className="px-4 py-3 text-right font-medium">
                        {t("cost.outputTokens")}
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {r.byModel.map((m) => (
                      <tr
                        key={m.model}
                        className="border-b border-slate-800/50"
                      >
                        <td className="px-4 py-3 font-mono text-xs">
                          {m.model}
                        </td>
                        <td className="px-4 py-3 text-right tabular-nums">
                          {formatCost(m.cost)}
                        </td>
                        <td className="px-4 py-3 text-right tabular-nums text-slate-400">
                          {formatTokens(m.inputTokens)}
                        </td>
                        <td className="px-4 py-3 text-right tabular-nums text-slate-400">
                          {formatTokens(m.outputTokens)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </section>

          {/* Compression Savings */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("cost.compressionSavings")}
            </h3>
            <div className="grid grid-cols-3 gap-3">
              <div className="flex items-center gap-3 rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3">
                <div className="rounded-full bg-blue-400/10 p-2">
                  <FileJson className="h-3.5 w-3.5 text-blue-400" />
                </div>
                <div>
                  <p className="text-xs text-slate-400">{t("cost.schemaCompression")}</p>
                  <p className="text-sm font-semibold tabular-nums">
                    {formatTokens(s.schemaSavedTokens)}
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-3 rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3">
                <div className="rounded-full bg-violet-400/10 p-2">
                  <FileText className="h-3.5 w-3.5 text-violet-400" />
                </div>
                <div>
                  <p className="text-xs text-slate-400">{t("cost.responseCompression")}</p>
                  <p className="text-sm font-semibold tabular-nums">
                    {formatTokens(s.responseSavedTokens)}
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-3 rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3">
                <div className="rounded-full bg-emerald-400/10 p-2">
                  <Terminal className="h-3.5 w-3.5 text-emerald-400" />
                </div>
                <div>
                  <p className="text-xs text-slate-400">{t("cost.rtkRewriting")}</p>
                  <p className="text-sm font-semibold tabular-nums">
                    {formatTokens(s.rtkSavedTokens)}
                  </p>
                </div>
              </div>
            </div>
          </section>

          {/* Hourly Trend Placeholder */}
          <section>
            <h3 className="mb-3 text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("cost.trend")}
            </h3>
            <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-8">
              {r.trend.length === 0 ? (
                <div className="flex flex-col items-center gap-2 text-sm text-slate-500">
                  <TrendingUp className="h-5 w-5" />
                  <p>{t("cost.noTrendData")}</p>
                </div>
              ) : (
                <div className="space-y-2">
                  {r.trend.slice(-12).map((t) => (
                    <div
                      key={t.ts}
                      className="flex items-center justify-between text-sm"
                    >
                      <span className="text-xs text-slate-500">
                        {new Date(t.ts).toLocaleString()}
                      </span>
                      <span className="font-mono text-xs tabular-nums">
                        {formatCost(t.cost)}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
