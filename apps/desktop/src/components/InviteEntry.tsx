import { Copy, Check } from "lucide-react";
import { useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";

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
        <p className="text-[11px] text-slate-600 mb-1">🎁 邀请好友</p>
        <div className="space-y-1">
          {INVITE_LINKS.global && (
            <button
              onClick={() => handleOpen(INVITE_LINKS.global)}
              className="flex items-center gap-1 text-[11px] text-slate-500 hover:text-slate-300 transition-colors w-full text-left cursor-pointer"
            >
              <span className="truncate">🌍 {INVITE_LINKS.global}</span>
            </button>
          )}
          <button
            onClick={() => handleOpen(INVITE_LINKS.cn)}
            className="flex items-center gap-1 text-[11px] text-slate-500 hover:text-slate-300 transition-colors w-full text-left cursor-pointer"
          >
            <span className="truncate">🇨🇳 {INVITE_LINKS.cn}</span>
          </button>
        </div>
      </div>
    );
  }

  if (variant === "dashboard-card") {
    return (
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
        <h3 className="text-sm font-semibold text-slate-200">🎁 邀请好友体验 TokenFleet</h3>
        <div className="space-y-2">
          {INVITE_LINKS.global && (
            <div
              onClick={() => handleOpen(INVITE_LINKS.global)}
              className="flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-800/50 px-3 py-2 cursor-pointer hover:border-slate-500 transition-colors"
            >
              <span className="text-xs text-slate-300 shrink-0">🌍</span>
              <span className="text-xs text-slate-400 truncate flex-1 font-mono">{INVITE_LINKS.global}</span>
              <button
                onClick={(e) => void handleCopy(e, "global", INVITE_LINKS.global)}
                className="shrink-0 text-xs text-brand-400 hover:text-brand-300 transition-colors"
              >
                {copied === "global" ? "已复制" : "复制"}
              </button>
            </div>
          )}
          <div
            onClick={() => handleOpen(INVITE_LINKS.cn)}
            className="flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-800/50 px-3 py-2 cursor-pointer hover:border-slate-500 transition-colors"
          >
            <span className="text-xs text-slate-300 shrink-0">🇨🇳</span>
            <span className="text-xs text-slate-400 truncate flex-1 font-mono">{INVITE_LINKS.cn}</span>
            <button
              onClick={(e) => void handleCopy(e, "cn", INVITE_LINKS.cn)}
              className="shrink-0 text-xs text-brand-400 hover:text-brand-300 transition-colors"
            >
              {copied === "cn" ? "已复制" : "复制"}
            </button>
          </div>
        </div>
      </div>
    );
  }

  // settings-section
  return (
    <div className="space-y-3">
      <h3 className="text-xs font-semibold text-slate-300">🎁 推荐计划</h3>
      <div className="space-y-2">
        {INVITE_LINKS.global && (
          <div
            onClick={() => handleOpen(INVITE_LINKS.global)}
            className="flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-800/50 px-3 py-2 cursor-pointer hover:border-slate-500 transition-colors"
          >
            <span className="text-xs text-slate-300 shrink-0">🌍 国际站</span>
            <span className="text-xs text-slate-400 truncate flex-1 font-mono">{INVITE_LINKS.global}</span>
            <button
              onClick={(e) => void handleCopy(e, "global", INVITE_LINKS.global)}
              className="shrink-0 text-xs text-brand-400 hover:text-brand-300 transition-colors"
            >
              {copied === "global" ? "已复制" : "复制"}
            </button>
          </div>
        )}
        <div
          onClick={() => handleOpen(INVITE_LINKS.cn)}
          className="flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-800/50 px-3 py-2 cursor-pointer hover:border-slate-500 transition-colors"
        >
          <span className="text-xs text-slate-300 shrink-0">🇨🇳 中国站</span>
          <span className="text-xs text-slate-400 truncate flex-1 font-mono">{INVITE_LINKS.cn}</span>
          <button
            onClick={(e) => void handleCopy(e, "cn", INVITE_LINKS.cn)}
            className="shrink-0 text-xs text-brand-400 hover:text-brand-300 transition-colors"
          >
            {copied === "cn" ? "已复制" : "复制"}
          </button>
        </div>
      </div>
    </div>
  );
}