import { Server } from "lucide-react";

interface ProviderNodeProps {
  providerName: string;
}

export function ProviderNode({ providerName }: ProviderNodeProps): React.JSX.Element {
  return (
    <div className="flex flex-col items-center rounded-lg border border-slate-800 bg-slate-900/40 px-3 py-2">
      <Server className="mb-1 h-3.5 w-3.5 text-slate-500" />
      <span className="text-xs text-slate-400">{providerName}</span>
    </div>
  );
}
