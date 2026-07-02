import { useEffect } from "react";
import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { Channel } from "../../invoke";
import { maskBaseUrl, getHealthColor } from "./topologyUtils";

interface ChannelDetailDrawerProps {
  channel: Channel | null;
  upstreamName: string;
  providerName: string;
  onClose: () => void;
}

const healthBadgeClass = {
  green: "bg-emerald-500/10 text-emerald-400 border-emerald-500/20",
  yellow: "bg-yellow-500/10 text-yellow-400 border-yellow-500/20",
  red: "bg-red-500/10 text-red-400 border-red-500/20",
} as const;

const healthLabel = {
  green: "dashboard.topology.detail.healthy",
  yellow: "dashboard.topology.detail.degraded",
  red: "dashboard.topology.detail.unhealthy",
} as const;

function Field({ label, value }: { label: string; value: string }): React.JSX.Element {
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-[11px] font-medium text-slate-500">{label}</span>
      <span className="text-sm text-slate-300">{value}</span>
    </div>
  );
}

export function ChannelDetailDrawer({
  channel,
  upstreamName,
  providerName,
  onClose,
}: ChannelDetailDrawerProps): React.JSX.Element | null {
  const { t } = useTranslation();

  // Close on Esc
  useEffect(() => {
    if (!channel) return;
    const handleKey = (e: KeyboardEvent): void => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [channel, onClose]);

  if (!channel) return null;

  const color = getHealthColor(channel);
  const maskedUrl = maskBaseUrl(channel.baseUrl);
  const cooldownDisplay = channel.cooldownUntil
    ? new Date(channel.cooldownUntil).toLocaleString()
    : "—";
  const quotaDisplay = channel.monthlyQuota != null
    ? `$${channel.monthlyQuota.toFixed(2)}`
    : t("dashboard.topology.detail.unlimited");

  return (
    <>
      {/* Overlay */}
      <div
        className="fixed inset-0 z-40 bg-black/40"
        onClick={onClose}
      />

      {/* Drawer */}
      <div className="fixed right-0 top-0 z-50 flex h-full w-80 flex-col border-l border-slate-800 bg-slate-900 shadow-xl transition-transform duration-200 ease-out">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-slate-800 px-4 py-3">
          <h3 className="text-sm font-semibold text-slate-200">{channel.name}</h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-500 hover:bg-slate-800 hover:text-slate-300"
          >
            <X size={16} />
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 space-y-4 overflow-auto p-4">
          {/* Health badge */}
          <span className={`inline-flex rounded border px-2 py-0.5 text-xs ${healthBadgeClass[color]}`}>
            {t(healthLabel[color])}
          </span>

          <Field label={t("dashboard.topology.detail.provider")} value={providerName} />
          <Field label={t("dashboard.topology.detail.upstreamName")} value={upstreamName} />
          <Field label={t("dashboard.topology.detail.protocol")} value={channel.protocol} />
          <Field label={t("dashboard.topology.detail.billingType")} value={channel.billingType} />
          <Field label={t("dashboard.topology.detail.baseUrl")} value={maskedUrl} />
          <Field label={t("dashboard.topology.detail.priority")} value={String(channel.priority)} />
          <Field label={t("dashboard.topology.detail.consecutiveFailures")} value={String(channel.consecutiveFailures)} />
          <Field label={t("dashboard.topology.detail.cooldownUntil")} value={cooldownDisplay} />
          <Field label={t("dashboard.topology.detail.monthlyQuota")} value={quotaDisplay} />
          <Field label={t("dashboard.topology.detail.quotaPolicy")} value={channel.quotaPolicy} />
        </div>
      </div>
    </>
  );
}
