import { useTranslation } from "react-i18next";
import { useEffect, useState } from "react";
import { Plus, Trash2, RefreshCw, Shield, Wifi } from "lucide-react";
import { listProviders, listModels, listChannels } from "../invoke";
import type { Provider, Model, Channel } from "../invoke";

function Spinner() {
  return <RefreshCw className="h-4 w-4 animate-spin text-slate-400" />;
}

function EmptyState({ message }: { message: string }) {
  return (
    <div className="flex flex-col items-center justify-center py-12 text-slate-500">
      <Shield className="mb-3 h-8 w-8" />
      <p className="text-sm">{message}</p>
    </div>
  );
}

export default function ChannelPage() {
  const { t } = useTranslation();
  const [providers, setProviders] = useState<Provider[]>([]);
  const [models, setModels] = useState<Model[]>([]);
  const [channels, setChannels] = useState<Channel[]>([]);
  const [loading, setLoading] = useState(true);

  const fetchData = async () => {
    setLoading(true);
    try {
      const [p, m, c] = await Promise.all([
        listProviders(),
        listModels(),
        listChannels(),
      ]);
      setProviders(p);
      setModels(m);
      setChannels(c);
    } catch {
      // Backend not yet connected -- show empty state
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    fetchData();
  }, []);

  return (
    <div className="space-y-6">
      {/* Page Title */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold">{t("channels.title")}</h2>
          <p className="text-sm text-slate-400">
            {t("channels.subtitle")}
          </p>
        </div>
        <button
          className="inline-flex items-center gap-2 rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-700 disabled:opacity-50"
          disabled
        >
          <Plus className="h-4 w-4" />
          {t("channels.addProvider")}
        </button>
      </div>

      {loading ? (
        <div className="flex items-center justify-center py-16">
          <Spinner />
        </div>
      ) : (
        <div className="grid gap-6 lg:grid-cols-3">
          {/* Providers Column */}
          <section className="space-y-3">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("channels.providers")} ({providers.length})
            </h3>
            {providers.length === 0 ? (
              <EmptyState message={t("channels.noProviders")} />
            ) : (
              <div className="space-y-2">
                {providers.map((p) => (
                  <div
                    key={p.id}
                    className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3"
                  >
                    <div>
                      <p className="text-sm font-medium">{p.name}</p>
                      <p className="text-xs text-slate-500">
                        {t("channels.models_count", { count: models.filter((m) => m.providerId === p.id).length })}
                      </p>
                    </div>
                    <button
                      className="rounded p-1 text-slate-500 transition-colors hover:bg-slate-800 hover:text-red-400"
                      disabled
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </section>

          {/* Models Column */}
          <section className="space-y-3">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("channels.models")} ({models.length})
            </h3>
            {models.length === 0 ? (
              <EmptyState message={t("channels.noModels")} />
            ) : (
              <div className="space-y-2">
                {models.slice(0, 8).map((m) => (
                  <div
                    key={m.id}
                    className="rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3"
                  >
                    <div className="flex items-center justify-between">
                      <p className="text-sm font-medium">{m.clientName}</p>
                      <span className="text-xs text-slate-500">
                        {(m.contextWindow ?? 0).toLocaleString()}{" "}{t("channels.contextWindow")}
                      </span>
                    </div>
                    <p className="mt-1 text-xs text-slate-500">
                      ${m.priceInput}/M in &middot; ${m.priceOutput}/M out
                    </p>
                    <p className="text-xs text-slate-600">
                      {t("channels.channels_count", { count: channels.filter((c) => c.modelId === m.id).length })}
                    </p>
                  </div>
                ))}
              </div>
            )}
          </section>

          {/* Channels Column */}
          <section className="space-y-3">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              {t("channels.channels")} ({channels.length})
            </h3>
            {channels.length === 0 ? (
              <EmptyState message={t("channels.noChannels")} />
            ) : (
              <div className="space-y-2">
                {channels.slice(0, 8).map((c) => (
                  <div
                    key={c.id}
                    className="rounded-lg border border-slate-800 bg-slate-900/50 px-4 py-3"
                  >
                    <div className="flex items-center justify-between">
                      <p className="text-sm font-medium">{c.name}</p>
                      {c.healthStatus === "Healthy" ? (
                        <Wifi className="h-3.5 w-3.5 text-emerald-400" />
                      ) : c.healthStatus === "Degraded" ? (
                        <Wifi className="h-3.5 w-3.5 text-amber-400" />
                      ) : (
                        <Wifi className="h-3.5 w-3.5 text-red-400" />
                      )}
                    </div>
                    <p className="text-xs text-slate-500">
                      {c.protocol} &middot; {c.billingType} &middot; P
                      {c.priority}
                    </p>
                    <p className="text-xs text-slate-600 truncate">
                      {c.baseUrl}
                    </p>
                  </div>
                ))}
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
