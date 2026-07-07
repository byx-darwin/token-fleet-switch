import { Server } from "lucide-react";

interface ProviderNodeProps {
  providerName: string;
}

export function ProviderNode({ providerName }: ProviderNodeProps): React.JSX.Element {
  return (
    <div className="flex flex-col items-center rounded-lg border border-border bg-card/80 px-3 py-2">
      <Server className="mb-1 h-3.5 w-3.5 text-muted-foreground" />
      <span className="text-xs text-muted-foreground">{providerName}</span>
    </div>
  );
}
