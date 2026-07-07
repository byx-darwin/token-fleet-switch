import { useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button } from "./ui/button";
import { Card } from "./ui/card";

interface InviteLinks {
  cn: string;
  global: string;
}

const INVITE_LINKS: InviteLinks = {
  cn: "https://tokenfleet.cn/default/sign-up?aff=36OY",
  global: "https://tokenfleet.ai/default/sign-up?aff=itF4",
};

interface Props {
  variant: "sidebar" | "dashboard-card" | "settings-section";
}

export default function InviteEntry({ variant }: Props): React.JSX.Element {
  const [copied, setCopied] = useState<string | null>(null);

  const handleOpen = (url: string): void => {
    void openUrl(url);
  };

  const handleCopy = async (e: React.MouseEvent, key: string, url: string): Promise<void> => {
    e.stopPropagation(); // Don't open link when clicking copy
    try {
      await navigator.clipboard.writeText(url);
      setCopied(key);
      setTimeout(() => setCopied(null), 2000);
    } catch {
      const input = document.createElement("input");
      input.value = url;
      document.body.appendChild(input);
      input.select();
      document.execCommand("copy");
      document.body.removeChild(input);
      setCopied(key);
      setTimeout(() => setCopied(null), 2000);
    }
  };

  if (variant === "sidebar") {
    return (
      <div className="px-4 py-2">
        <p className="text-[11px] text-muted-foreground mb-1">🎁 邀请好友</p>
        <div className="space-y-0.5">
          {INVITE_LINKS.global && (
            <Button
              variant="link"
              size="sm"
              onClick={() => handleOpen(INVITE_LINKS.global)}
              className="h-auto py-0 text-[11px] text-muted-foreground hover:text-foreground justify-start w-full font-normal"
            >
              <span className="truncate">🌍 {INVITE_LINKS.global}</span>
            </Button>
          )}
          <Button
            variant="link"
            size="sm"
            onClick={() => handleOpen(INVITE_LINKS.cn)}
            className="h-auto py-0 text-[11px] text-muted-foreground hover:text-foreground justify-start w-full font-normal"
          >
            <span className="truncate">🇨🇳 {INVITE_LINKS.cn}</span>
          </Button>
        </div>
      </div>
    );
  }

  if (variant === "dashboard-card") {
    return (
      <Card className="p-4 space-y-3">
        <h3 className="text-sm font-semibold text-foreground">🎁 邀请好友体验 TokenFleet</h3>
        <div className="space-y-2">
          {INVITE_LINKS.global && (
            <div
              onClick={() => handleOpen(INVITE_LINKS.global)}
              className="flex items-center gap-2 rounded-lg border border-border bg-muted/50 px-3 py-2 cursor-pointer hover:border-muted-foreground/50 transition-colors"
            >
              <span className="text-xs text-foreground shrink-0">🌍</span>
              <span className="text-xs text-muted-foreground truncate flex-1 font-mono">{INVITE_LINKS.global}</span>
              <Button
                variant="link"
                size="sm"
                onClick={(e) => void handleCopy(e, "global", INVITE_LINKS.global)}
                className="h-auto py-0 text-xs text-brand-400 hover:text-brand-300 shrink-0"
              >
                {copied === "global" ? "已复制" : "复制"}
              </Button>
            </div>
          )}
          <div
            onClick={() => handleOpen(INVITE_LINKS.cn)}
            className="flex items-center gap-2 rounded-lg border border-border bg-muted/50 px-3 py-2 cursor-pointer hover:border-muted-foreground/50 transition-colors"
          >
            <span className="text-xs text-foreground shrink-0">🇨🇳</span>
            <span className="text-xs text-muted-foreground truncate flex-1 font-mono">{INVITE_LINKS.cn}</span>
            <Button
              variant="link"
              size="sm"
              onClick={(e) => void handleCopy(e, "cn", INVITE_LINKS.cn)}
              className="h-auto py-0 text-xs text-brand-400 hover:text-brand-300 shrink-0"
            >
              {copied === "cn" ? "已复制" : "复制"}
            </Button>
          </div>
        </div>
      </Card>
    );
  }

  // settings-section
  return (
    <div className="space-y-3">
      <h3 className="text-xs font-semibold text-foreground">🎁 推荐计划</h3>
      <div className="space-y-2">
        {INVITE_LINKS.global && (
          <div
            onClick={() => handleOpen(INVITE_LINKS.global)}
            className="flex items-center gap-2 rounded-lg border border-border bg-muted/50 px-3 py-2 cursor-pointer hover:border-muted-foreground/50 transition-colors"
          >
            <span className="text-xs text-foreground shrink-0">🌍 国际站</span>
            <span className="text-xs text-muted-foreground truncate flex-1 font-mono">{INVITE_LINKS.global}</span>
            <Button
              variant="link"
              size="sm"
              onClick={(e) => void handleCopy(e, "global", INVITE_LINKS.global)}
              className="h-auto py-0 text-xs text-brand-400 hover:text-brand-300 shrink-0"
            >
              {copied === "global" ? "已复制" : "复制"}
            </Button>
          </div>
        )}
        <div
          onClick={() => handleOpen(INVITE_LINKS.cn)}
          className="flex items-center gap-2 rounded-lg border border-border bg-muted/50 px-3 py-2 cursor-pointer hover:border-muted-foreground/50 transition-colors"
        >
          <span className="text-xs text-foreground shrink-0">🇨🇳 中国站</span>
          <span className="text-xs text-muted-foreground truncate flex-1 font-mono">{INVITE_LINKS.cn}</span>
          <Button
            variant="link"
            size="sm"
            onClick={(e) => void handleCopy(e, "cn", INVITE_LINKS.cn)}
            className="h-auto py-0 text-xs text-brand-400 hover:text-brand-300 shrink-0"
          >
            {copied === "cn" ? "已复制" : "复制"}
          </Button>
        </div>
      </div>
    </div>
  );
}
