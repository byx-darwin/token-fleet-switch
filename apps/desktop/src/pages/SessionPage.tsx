import { useTranslation } from "react-i18next";
import { useEffect, useState, useCallback } from "react";
import {
  Search,
  MessageSquareText,
  Calendar,
  FolderOpen,
  MessageCircle,
  Clock,
  ChevronRight,
  RefreshCw,
} from "lucide-react";
import {
  searchSessions,
  getSessionMessages,
  scanSessions,
} from "../invoke";
import type { SessionMeta, SessionMessage } from "../invoke";

const AGENT_LABELS: Record<string, string> = {
  ClaudeCode: "Claude Code",
  Cursor: "Cursor",
  Windsurf: "Windsurf",
  Cline: "Cline",
  KiloCode: "Kilo Code",
  Antigravity: "Antigravity",
  Augment: "Augment Code",
  GeminiCli: "Gemini CLI",
  Copilot: "Copilot",
  OpenCode: "OpenCode",
  Hermes: "Hermes",
  Pi: "Pi",
};

function formatDate(iso: string): string {
  const d = new Date(iso);
  return d.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export default function SessionPage() {
  const { t } = useTranslation();
  const [sessions, setSessions] = useState<SessionMeta[]>([]);
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [scanning, setScanning] = useState(false);
  const [messages, setMessages] = useState<SessionMessage[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [filterAgent, setFilterAgent] = useState<string>("");
  const [selectedSession, setSelectedSession] = useState<SessionMeta | null>(null);

  const fetchSessions = useCallback(async () => {
    setLoading(true);
    try {
      const s = await searchSessions("");
      setSessions(s);
    } catch {
      // Backend not yet connected
    } finally {
      setLoading(false);
    }
  }, [filterAgent]);

  useEffect(() => {
    fetchSessions();
  }, [fetchSessions]);

  const handleSearch = async () => {
    if (!query.trim()) {
      fetchSessions();
      return;
    }
    setLoading(true);
    try {
      const results = await searchSessions(query);
      setSessions(results);
    } catch {
      // Backend not connected
    } finally {
      setLoading(false);
    }
  };

  const handleScan = async () => {
    setScanning(true);
    try {
      await scanSessions();
      await fetchSessions();
    } catch {
      // Backend not connected
    } finally {
      setScanning(false);
    }
  };

  const handleSelect = async (session: SessionMeta) => {
    setSelectedId(session.externalId);
    setSelectedSession(session);
    try {
      const msgs = await getSessionMessages(session.externalId);
      setMessages(msgs);
    } catch {
      setMessages([]);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-end">
        <button
          onClick={handleScan}
          disabled={scanning}
          className="inline-flex items-center gap-2 rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-700 disabled:opacity-50"
        >
          <RefreshCw
            className={`h-4 w-4 ${scanning ? "animate-spin" : ""}`}
          />
          {scanning ? t("sessions.scanning") : t("sessions.scan")}
        </button>
      </div>

      {/* Search Bar */}
      <div className="flex gap-3">
        <div className="relative flex-1">
          <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-500" />
          <input
            type="text"
            placeholder={t("sessions.search")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleSearch()}
            className="w-full rounded-lg border border-slate-700 bg-slate-900 py-2.5 pl-10 pr-4 text-sm text-slate-200 placeholder:text-slate-500 focus:border-brand-500 focus:outline-none focus:ring-1 focus:ring-brand-500"
          />
        </div>
        <select
          value={filterAgent}
          onChange={(e) => setFilterAgent(e.target.value)}
          className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-200 focus:border-brand-500 focus:outline-none focus:ring-1 focus:ring-brand-500"
        >
          <option value="">{t("sessions.allAgents")}</option>
          {Object.entries(AGENT_LABELS).map(([key]) => (
            <option key={key} value={key}>
              {t(`agents.types.${key}`)}
            </option>
          ))}
        </select>
        <button
          onClick={handleSearch}
          className="rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-700"
        >
          {t("sessions.searchButton")}
        </button>
      </div>

      {/* Results */}
      <div className="grid gap-0 lg:grid-cols-5">
        {/* Session List */}
        <div className="lg:col-span-2 border border-slate-800 rounded-xl bg-slate-900/60 overflow-hidden">
          <div className="border-b border-slate-800 px-4 py-3">
            <p className="text-xs font-medium text-slate-400">
              {t("sessions.count", { count: sessions.length })}
            </p>
          </div>

          {loading ? (
            <div className="flex items-center justify-center py-12">
              <MessageSquareText className="h-5 w-5 animate-pulse text-slate-400" />
            </div>
          ) : sessions.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-12 text-slate-500">
              <MessageSquareText className="mb-3 h-8 w-8" />
              <p className="text-sm">{t("sessions.noSessions")}</p>
              <p className="text-xs">{t("sessions.noSessionsHint")}</p>
            </div>
          ) : (
            <div className="divide-y divide-slate-800/50 overflow-y-auto max-h-[60vh]">
              {sessions.map((s) => (
                <button
                  key={s.id}
                  onClick={() => handleSelect(s)}
                  className={`w-full px-4 py-3 text-left transition-colors hover:bg-slate-800/40 ${
                    selectedId === s.externalId ? "bg-slate-800/60" : ""
                  }`}
                >
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-medium">
                      {t(`agents.types.${s.agentType}`)}
                    </span>
                    <ChevronRight className="h-3.5 w-3.5 text-slate-600" />
                  </div>
                  <p className="mt-1 text-sm leading-tight truncate">
                    {s.title || t("sessions.untitled")}
                  </p>
                  <div className="mt-1.5 flex items-center gap-3 text-xs text-slate-500">
                    <span className="inline-flex items-center gap-1">
                      <Calendar className="h-3 w-3" />
                      {formatDate(s.lastActiveAt)}
                    </span>
                    <span className="inline-flex items-center gap-1">
                      <MessageCircle className="h-3 w-3" />
                      {s.messageCount}
                    </span>
                    {s.projectPath && (
                      <span className="inline-flex items-center gap-1 truncate">
                        <FolderOpen className="h-3 w-3 shrink-0" />
                        <span className="truncate">{s.projectPath}</span>
                      </span>
                    )}
                  </div>
                </button>
              ))}
            </div>
          )}
        </div>

        {/* Conversation Panel */}
        <div className="lg:col-span-3 border border-slate-800 rounded-xl bg-slate-900/60 overflow-hidden lg:ml-[-1px] lg:rounded-l-none">
          <div className="border-b border-slate-800 px-4 py-3">
            <p className="text-xs font-medium text-slate-400">
              {t("sessions.preview")}
            </p>
          </div>

          {!selectedId ? (
            <div className="flex flex-col items-center justify-center py-16 text-slate-500">
              <MessageSquareText className="mb-3 h-8 w-8" />
              <p className="text-sm">{t("sessions.selectToPreview")}</p>
            </div>
          ) : messages.length > 0 ? (
            <div className="flex flex-col h-[60vh]">
              {/* Session Header */}
              <div className="px-4 py-3 border-b border-slate-800/50 bg-slate-900/40 shrink-0">
                <h3 className="text-base font-semibold">
                  {selectedSession?.title || t("sessions.untitled")}
                </h3>
                <p className="text-xs text-slate-400">
                  {selectedSession
                    ? t(`agents.types.${selectedSession.agentType}`)
                    : ""}{" "}
                  &middot; {messages.length} {t("sessions.messages")}
                </p>
              </div>

              {/* Messages List */}
              <div className="overflow-y-auto flex-1 p-4 space-y-3">
                {messages.map((msg, index) => {
                  const isUser = msg.role === "user";
                  return (
                    <div
                      key={index}
                      className={`flex ${isUser ? "justify-end" : "justify-start"}`}
                    >
                      <div
                        className={`max-w-[85%] rounded-lg border p-3 ${
                          isUser
                            ? "border-brand-800/50 bg-brand-950/30"
                            : "border-slate-800 bg-slate-900/80"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-2 mb-1.5">
                          <span
                            className={`text-xs font-semibold ${
                              isUser ? "text-brand-400" : "text-slate-400"
                            }`}
                          >
                            {isUser ? t("sessions.you") : t("sessions.assistant")}
                          </span>
                          <span className="text-xs text-slate-500">
                            {formatDate(msg.timestamp)}
                          </span>
                        </div>
                        <p className="text-sm text-slate-200 whitespace-pre-wrap break-words">
                          {msg.content}
                        </p>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          ) : (
            <div className="flex items-center justify-center py-16 text-slate-500">
              <Clock className="h-5 w-5 animate-pulse" />
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
