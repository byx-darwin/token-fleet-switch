import type { Channel, Model } from "../../invoke";
import { selectPrimaryChannel } from "./topologyUtils";
import { FlowArrow } from "./FlowArrow";
import { ChannelNode } from "./ChannelNode";
import { ProviderNode } from "./ProviderNode";

interface ModelFlowRowProps {
  model: Model;
  channels: Channel[];
  providerName: string;
  onChannelClick: (channel: Channel) => void;
  /** When set, the channel with this ID is visually marked as failed (simulated failover) */
  simulatedFailedId?: string | null;
}

export function ModelFlowRow({
  model,
  channels,
  providerName,
  onChannelClick,
  simulatedFailedId,
}: ModelFlowRowProps): React.JSX.Element {
  // Determine primary channel (considering simulated failure)
  const effectiveChannels = simulatedFailedId
    ? channels.map((ch) =>
        ch.id === simulatedFailedId ? { ...ch, healthStatus: "Unavailable" as const } : ch,
      )
    : channels;

  const primary = selectPrimaryChannel(effectiveChannels);

  return (
    <div className="flex items-center gap-2">
      {/* Model node */}
      <div className="flex flex-col items-center rounded-lg border border-slate-700 bg-slate-800/80 px-4 py-3">
        <span className="text-xs font-medium text-slate-300">{model.clientName}</span>
        <span className="mt-0.5 text-[10px] text-slate-500">Model</span>
      </div>

      {channels.length === 0 ? (
        <>
          <FlowArrow animated={false} />
          <span className="text-xs text-slate-600 italic">无通道</span>
        </>
      ) : (
        <>
          {/* Arrow from Model to first Channel */}
          <FlowArrow animated={primary !== null} />

          {/* Channel chain */}
          {channels.map((channel, idx) => {
            const isPrimary = primary?.id === channel.id;
            const isFailed = channel.id === simulatedFailedId;

            return (
              <div key={channel.id} className="flex items-center">
                <ChannelNode
                  channel={channel}
                  isPrimary={isPrimary}
                  animationActive={isPrimary && !isFailed}
                  onClick={() => onChannelClick(channel)}
                />
                {idx < channels.length - 1 && (
                  <FlowArrow animated={false} />
                )}
              </div>
            );
          })}

          {/* Arrow to Provider */}
          <FlowArrow animated={primary !== null} />
        </>
      )}

      {/* Provider node */}
      <ProviderNode providerName={providerName} />
    </div>
  );
}
