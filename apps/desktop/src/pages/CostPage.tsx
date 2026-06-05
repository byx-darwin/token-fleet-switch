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
  ChevronRight,
  X,
  Clock,
} from "lucide-react";
import { getProjectReport, getCompressionSavings, getModelCostRecords } from "../invoke";
import type { ProjectReport, CompressionSavingsReport, ModelCostRecord } from "../invoke";

function formatCost(c: unknown): string {
  return `$${Number(c ?? 0).toFixed(4)}`;
}

function formatTokens(n: unknown): string {
  const v = Number(n ?? 0);
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1)}K`;
  return v.toString();
}

export default function CostPage(): React.JSX.Element {
  const { t } = useTranslation();
  const [selectedProject, setSelectedProject] = useState<string>("");
  const [report, setReport] = useState<ProjectReport | null>(null);
  const [savings, setSavings] = useState<CompressionSavingsReport | null>(null);
  const [loading, setLoading] = useState(false);

  // Model detail view state
  const [selectedModel, setSelectedModel] = useState<string | null>(null);
  const [modelRecords, setModelRecords] = useState<ModelCostRecord[]>([]);
  const [loadingDetail, setLoadingDetail] = useState(false);

  // list_projects backend command not yet implemented; project list is empty.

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

  function handleSelectModel(modelName: string): void {
    if (selectedModel === modelName) {
      setSelectedModel(null);
      setModelRecords([]);
      return;
    }
    setSelectedModel(modelName);
    setLoadingDetail(true);
    getModelCostRecords(selectedProject, modelName)
      .then((records) => {
        setModelRecords(records.sort((a, b) =>
          new Date(b.timestamp).getTime() - new Date(a.timestamp).getTime()
        ));
      })
      .catch(() => {
        setModelRecords([]);
      })
      .finally(() => setLoadingDetail(false));
  }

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
      {/* Project Selector */}
      <div className="flex items-center justify-end">
        <select
          value={selectedProject}
          onChange={(e) => setSelectedProject(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-200 focus:border-brand-500 focus:outline-none focus:ring-1 focus:ring-brand-500"
        >
          <option value="">{t("cost.noProjects")}</option>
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
                        className={`border-b border-slate-800/50 cursor-pointer transition-colors ${
                          selectedModel === m.model
                            ? "bg-brand-500/10"
                            : "hover:bg-slate-800/50"
                        }`}
                        onClick={() => handleSelectModel(m.model)}
                      >
                        <td className="px-4 py-3 font-mono text-xs">
                          <div className="flex items-center gap-1.5">
                            <ChevronRight className={`h-3 w-3 transition-transform ${
                              selectedModel === m.model ? "rotate-90" : ""
                            } text-slate-500`} />
                            {m.model}
                          </div>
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

          {/* Model Detail Panel */}
          {selectedModel && (
            <section>
              <div className="mb-3 flex items-center gap-2">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
                  {t("cost.modelDetails", "Model Details")}
                </h3>
                <span className="rounded bg-slate-800 px-2 py-0.5 font-mono text-xs text-slate-300">
                  {selectedModel}
                </span>
                <button
                  onClick={() => { setSelectedModel(null); setModelRecords([]); }}
                  className="ml-auto rounded p-1 hover:bg-slate-800"
                  aria-label="Close detail panel"
                >
                  <X className="h-3.5 w-3.5 text-slate-400" />
                </button>
              </div>
              <div className="rounded-xl border border-slate-800 bg-slate-900/60 overflow-hidden">
                {loadingDetail ? (
                  <div className="flex items-center justify-center py-8">
                    <Clock className="h-4 w-4 animate-pulse text-slate-400" />
                  </div>
                ) : modelRecords.length === 0 ? (
                  <div className="px-4 py-8 text-center text-sm text-slate-500">
                    {t("cost.noRequestLogs", "No request records found for this model")}
                  </div>
                ) : (
                  <>
                    {/* Summary bar */}
                    <div className="flex gap-4 border-b border-slate-800 bg-slate-900/80 px-4 py-3 text-xs">
                      <span className="text-slate-400">
                        {modelRecords.length} {t("cost.requests", "requests")}
                      </span>
                      <span className="text-slate-400">
                        {t("cost.totalCost")}: {formatCost(
                          modelRecords.reduce((sum, r) => sum + r.cost, 0)
                        )}
                      </span>
                      <span className="text-slate-400">
                        {t("cost.inputTokens")}: {formatTokens(
                          modelRecords.reduce((sum, r) => sum + r.inputTokens, 0)
                        )}
                      </span>
                      <span className="text-slate-400">
                        {t("cost.outputTokens")}: {formatTokens(
                          modelRecords.reduce((sum, r) => sum + r.outputTokens, 0)
                        )}
                      </span>
                    </div>
                    {/* Request log table */}
                    <table className="w-full text-sm">
                      <thead>
                        <tr className="border-b border-slate-800 text-xs text-slate-400">
                          <th className="px-4 py-2 text-left font-medium">{t("cost.timestamp", "Time")}</th>
                          <th className="px-4 py-2 text-left font-medium">{t("cost.agentType", "Agent")}</th>
                          <th className="px-4 py-2 text-right font-medium">{t("cost.inputTokens")}</th>
                          <th className="px-4 py-2 text-right font-medium">{t("cost.outputTokens")}</th>
                          <th className="px-4 py-2 text-right font-medium">{t("cost.saved", "Saved")}</th>
                          <th className="px-4 py-2 text-right font-medium">{t("cost.costColumn")}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {modelRecords.map((rec) => (
                          <tr
                            key={rec.id}
                            className="border-b border-slate-800/30 text-xs"
                          >
                            <td className="px-4 py-2 text-slate-400 tabular-nums">
                              {new Date(rec.timestamp).toLocaleString()}
                            </td>
                            <td className="px-4 py-2">
                              <span className="rounded bg-slate-800 px-1.5 py-0.5 font-mono text-slate-300">
                                {rec.agentType}
                              </span>
                            </td>
                            <td className="px-4 py-2 text-right tabular-nums text-slate-400">
                              {formatTokens(rec.inputTokens)}
                            </td>
                            <td className="px-4 py-2 text-right tabular-nums text-slate-400">
                              {formatTokens(rec.outputTokens)}
                            </td>
                            <td className="px-4 py-2 text-right tabular-nums text-emerald-400">
                              {formatTokens(
                                rec.schemaSavedTokens + rec.responseSavedTokens + rec.rtkSavedTokens
                              )}
                            </td>
                            <td className="px-4 py-2 text-right tabular-nums font-medium">
                              {formatCost(rec.cost)}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </>
                )}
              </div>
            </section>
          )}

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
