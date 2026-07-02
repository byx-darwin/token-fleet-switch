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
  // Determine primary channel (considering simulated failures)
  const effectiveChannels = channels.map((ch) =>
    failedChannelIds?.includes(ch.id) ? { ...ch, healthStatus: "Unavailable" as const } : ch,
  );

  const primary = selectPrimaryChannel(effectiveChannels);

  return (
    <div className="flex items-start gap-3">
      {/* Model node — fixed on the left */}
      <div className="flex shrink-0 flex-col items-center rounded-lg border border-slate-700 bg-slate-800/80 px-4 py-3">
        <span className="text-xs font-medium text-slate-300">{model.clientName}</span>
        <span className="mt-0.5 text-[10px] text-slate-500">{providerName}</span>
      </div>

      {channels.length === 0 ? (
        <div className="flex items-center gap-2 py-3">
          <FlowArrow animated={false} />
          <span className="text-xs text-slate-600 italic">无通道</span>
        </div>
      ) : (
        /* Vertical channel list */
        <div className="flex flex-col gap-1.5">
          {channels.map((channel) => {
            const isPrimary = primary?.id === channel.id;
            const isFailed = failedChannelIds?.includes(channel.id) ?? false;
            const binding = bindings.get(channel.id);

            return (
              <div key={channel.id} className="flex items-center gap-2">
                <FlowArrow animated={isPrimary && !isFailed} />
                <ChannelNode
                  channel={channel}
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
