import type { Channel, ChannelModelBinding, Model } from "../../invoke";
import { selectPrimaryChannel } from "./topologyUtils";
import { FlowArrow } from "./FlowArrow";
import { ChannelNode } from "./ChannelNode";

interface ModelFlowRowProps {
  model: Model;
  channels: Channel[];
  providerName: string;
  /** Channel→binding map for upstream names */
  bindings: Map<string, ChannelModelBinding>;
  onChannelClick: (channel: Channel) => void;
  /** IDs of channels visually marked as failed (simulated failover) */
  failedChannelIds?: string[];
}

export function ModelFlowRow({
  model,
  channels,
  providerName,
  bindings,
  onChannelClick,
  failedChannelIds,
}: ModelFlowRowProps): React.JSX.Element {
  // In simulation mode, primary = first channel not in the failed list (by priority)
  // In normal mode, primary = first enabled+Healthy channel
  const simulating = (failedChannelIds?.length ?? 0) > 0;
  const primary = simulating
    ? channels.find((ch) => !failedChannelIds!.includes(ch.id)) ?? null
    : selectPrimaryChannel(channels);

  return (
    <div className="flex items-start gap-3">
      {/* Model node — fixed on the left */}
      <div className="flex shrink-0 flex-col items-center rounded-lg border border-border bg-muted/80 px-4 py-3">
        <span className="text-xs font-medium text-foreground/80">{model.clientName}</span>
        <span className="mt-0.5 text-[10px] text-muted-foreground">{providerName}</span>
      </div>

      {channels.length === 0 ? (
        <div className="flex items-center gap-2 py-3">
          <FlowArrow animated={false} />
          <span className="text-xs text-muted-foreground/60 italic">无通道</span>
        </div>
      ) : (
        /* Vertical channel list */
        <div className="flex flex-col gap-1.5">
          {channels.map((channel) => {
            const isPrimary = primary?.id === channel.id;
            const isFailed = failedChannelIds?.includes(channel.id) ?? false;
            const binding = bindings.get(channel.id);
            // Override healthStatus for failed channels so they render as red
            const displayChannel = isFailed
              ? { ...channel, healthStatus: "Unavailable" as const }
              : channel;

            return (
              <div key={channel.id} className="flex items-center gap-2">
                <FlowArrow animated={isPrimary && !isFailed} />
                <ChannelNode
                  channel={displayChannel}
                  isPrimary={isPrimary}
                  animationActive={isPrimary && !isFailed}
                  onClick={() => onChannelClick(channel)}
                  upstreamName={binding?.upstreamName}
                />
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
