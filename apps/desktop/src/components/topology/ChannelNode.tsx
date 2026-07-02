import type { Channel } from "../../invoke";
import { getHealthColor } from "./topologyUtils";

interface ChannelNodeProps {
  channel: Channel;
  isPrimary: boolean;
  animationActive: boolean;
  onClick: () => void;
  /** Protocol display name, e.g. "OpenAI Chat" */
  protocol?: string;
  /** Upstream model name this channel routes to */
  upstreamName?: string;
}

const colorMap = {
  green: "bg-emerald-500",
  yellow: "bg-yellow-500",
  red: "bg-red-500",
} as const;

export function ChannelNode({ channel, isPrimary, animationActive, onClick, protocol, upstreamName }: ChannelNodeProps): React.JSX.Element {
  const healthColor = getHealthColor(channel);

  return (
    <button
      type="button"
      onClick={onClick}
      className={`relative flex flex-col items-center rounded-lg border px-4 py-3 text-left transition-all ${
        isPrimary
          ? "border-brand-500/50 bg-brand-500/5 shadow-sm shadow-brand-500/10"
          : "border-slate-700 bg-slate-900/60"
      } ${!isPrimary ? "opacity-70 hover:opacity-100" : ""}`}
    >
      {/* Health indicator */}
      <span className={`absolute left-2 top-2 h-2 w-2 rounded-full ${colorMap[healthColor]}`} />

      {/* Channel name */}
      <span className={`text-sm font-medium ${isPrimary ? "text-slate-100" : "text-slate-400"}`}>
        {channel.name}
      </span>

      {/* Priority badge */}
      <span className="mt-1 text-[10px] text-slate-500">
        P{channel.priority}
      </span>

      {/* Protocol + upstream */}
      {protocol && (
        <span className="mt-0.5 text-[10px] text-slate-500">
          {protocol}{upstreamName ? ` → ${upstreamName}` : ""}
        </span>
      )}

      {/* Flow dot indicator */}
      {animationActive && (
        <span className="mt-1 inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-brand-400" />
      )}
    </button>
  );
}
