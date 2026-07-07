import type { Channel } from "../../invoke";
import { getHealthColor } from "./topologyUtils";

interface ChannelNodeProps {
  channel: Channel;
  isPrimary: boolean;
  animationActive: boolean;
  onClick: () => void;
  /** Upstream model name this channel routes to */
  upstreamName?: string;
}

const PROTOCOL_LABELS: Record<string, string> = {
  AnthropicMessages: "Anthropic",
  anthropic_messages: "Anthropic",
  OpenaiChat: "OpenAI Chat",
  openai_chat: "OpenAI Chat",
  OpenaiResponses: "OpenAI Resp",
  openai_responses: "OpenAI Resp",
};

/** Parse protocols field — format: [{"protocol":"AnthropicMessages","path":"..."}] */
function parseProtocols(channel: Channel): string[] {
  const raw: unknown = channel.protocols;

  // Handle array (already parsed from JSON)
  if (Array.isArray(raw)) {
    return raw
      .map((item) => {
        if (typeof item === "string") return item;
        if (typeof item === "object" && item !== null && "protocol" in item)
          return String((item as Record<string, unknown>).protocol ?? "");
        return "";
      })
      .filter((s) => typeof s === "string" && s.length > 0);
  }

  // Handle JSON string
  if (typeof raw === "string" && raw.length > 0) {
    try {
      const arr: unknown = JSON.parse(raw);
      if (Array.isArray(arr)) {
        return arr
          .map((item) => {
            if (typeof item === "string") return item;
            if (typeof item === "object" && item !== null && "protocol" in item)
              return String((item as Record<string, unknown>).protocol ?? "");
            return "";
          })
          .filter((s) => typeof s === "string" && s.length > 0);
      }
    } catch { /* not valid JSON */ }
  }

  // Fall back to single protocol field
  return [String(channel.protocol ?? "")].filter((s) => s.length > 0);
}

function protocolLabel(p: string): string {
  return PROTOCOL_LABELS[p] ?? p;
}

const colorMap = {
  green: "bg-emerald-500",
  yellow: "bg-yellow-500",
  red: "bg-red-500",
} as const;

export function ChannelNode({ channel, isPrimary, animationActive, onClick, upstreamName }: ChannelNodeProps): React.JSX.Element {
  const healthColor = getHealthColor(channel);
  const protocols = parseProtocols(channel);

  return (
    <button
      type="button"
      onClick={onClick}
      className={`relative flex flex-col items-center rounded-lg border px-4 py-3 text-left transition-all ${
        isPrimary
          ? "border-brand-500/50 bg-brand-500/5 shadow-sm shadow-brand-500/10"
          : "border-border bg-card"
      } ${!isPrimary ? "opacity-70 hover:opacity-100" : ""}`}
    >
      {/* Health indicator */}
      <span className={`absolute left-2 top-2 h-2 w-2 rounded-full ${colorMap[healthColor]}`} />

      {/* Channel name */}
      <span className={`text-sm font-medium ${isPrimary ? "text-foreground" : "text-muted-foreground"}`}>
        {channel.name}
      </span>

      {/* Priority badge */}
      <span className="mt-1 text-[10px] text-muted-foreground">
        P{channel.priority}
      </span>

      {/* Protocol + upstream */}
      <div className="mt-0.5 flex items-center gap-1 flex-wrap justify-center">
        {protocols.map((p) => (
          <span key={p} className="rounded border border-border bg-muted px-1 text-[9px] text-muted-foreground">
            {protocolLabel(p)}
          </span>
        ))}
        {upstreamName && (
          <span className="text-[10px] text-muted-foreground">→ {upstreamName}</span>
        )}
      </div>

      {/* Flow dot indicator */}
      {animationActive && (
        <span className="mt-1 inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-brand-400" />
      )}
    </button>
  );
}
