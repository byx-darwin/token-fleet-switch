import { useTranslation } from "react-i18next";
import type { Channel } from "../../invoke";
import { maskBaseUrl, getHealthColor } from "./topologyUtils";
import {
  Sheet,
  SheetContent,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";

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
      <span className="text-[11px] font-medium text-muted-foreground">{label}</span>
      <span className="text-sm text-foreground/80">{value}</span>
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
    <Sheet open={true} onOpenChange={(open) => { if (!open) onClose(); }}>
      <SheetContent side="right" className="w-80">
        <SheetHeader>
          <SheetTitle>{channel.name}</SheetTitle>
        </SheetHeader>

        <div className="flex-1 space-y-4 overflow-auto py-4">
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
      </SheetContent>
    </Sheet>
  );
}
