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
  Play,
  Trash2,
} from "lucide-react";
import {
  searchSessions,
  getSessionMessages,
  scanSessions,
  resumeSession,
  deleteSessions,
} from "../invoke";
import { ACTIVE_AGENTS, type AgentType, type SessionMeta, type SessionMessage } from "../invoke";
import { useToast } from "../components/Toast";

const ALL_AGENTS = ACTIVE_AGENTS;

interface TimeGroups {
  today: SessionMeta[];
  yesterday: SessionMeta[];
  thisWeek: SessionMeta[];
  older: SessionMeta[];
}

function groupByTime(sessions: SessionMeta[]): TimeGroups {
  const now = new Date();
  const today: SessionMeta[] = [];
  const yesterday: SessionMeta[] = [];
  const thisWeek: SessionMeta[] = [];
  const older: SessionMeta[] = [];

  for (const s of sessions) {
    const d = new Date(s.lastActiveAt);
    const diffDays = Math.floor(
      (now.getTime() - d.getTime()) / (1000 * 60 * 60 * 24),
    );
    if (diffDays === 0) today.push(s);
    else if (diffDays === 1) yesterday.push(s);
    else if (diffDays < 7) thisWeek.push(s);
    else older.push(s);
  }
  return { today, yesterday, thisWeek, older };
}

function formatDate(iso: string): string {
  const d = new Date(iso);
  return d.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** Extract the last 2 path segments for display. */
function projectDisplayName(projectPath: string): string {
  // Try to find a known TLD boundary to extract the project part
  // Patterns: -com-, -org-, -io-, -cn-, -dev-, -ai-, -app-
  const tlds = ["-com-", "-org-", "-io-", "-cn-", "-dev-", "-ai-", "-app-"];
  let bestIdx = -1;
  for (const tld of tlds) {
    const idx = projectPath.lastIndexOf(tld);
    if (idx > bestIdx) bestIdx = idx;
  }
  if (bestIdx >= 0) {
    // Return everything after the TLD (e.g. "TokenFleet-AI-token-fleet-switch")
    // Skip past the TLD separator: "-com-" → length 5
    const tldLen = projectPath.substring(bestIdx).split("-").slice(0, 2).join("-").length + 1;
    return projectPath.substring(bestIdx + tldLen);
  }
  // Fallback: return last 2 dash-separated segments
  const segs = projectPath.split("-").filter(Boolean);
  return segs.length >= 2 ? segs.slice(-2).join("/") : (segs[0] ?? projectPath);
}

export default function SessionPage(): React.JSX.Element {
  const { t } = useTranslation();
  const { addToast } = useToast();
  const [sessions, setSessions] = useState<SessionMeta[]>([]);
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [scanning, setScanning] = useState(false);
  const [messages, setMessages] = useState<SessionMessage[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [agentFilter, setAgentFilter] = useState<AgentType | "All">("All");
  const [projectFilter, setProjectFilter] = useState("");
  const [tagFilter, setTagFilter] = useState("");
  const [selectedSession, setSelectedSession] = useState<SessionMeta | null>(null);
  const [deleteConfirmId, setDeleteConfirmId] = useState<string | null>(null);

  const fetchSessions = useCallback(async () => {
    setLoading(true);
    try {
      const s = await searchSessions("");
      setSessions(s);
    } catch (e) {
      addToast("error", t("sessions.fetchError", "Failed to load sessions"));
      console.error("[SessionPage] fetchSessions failed:", e);
    } finally {
      setLoading(false);
    }
  }, [addToast, t]);

  useEffect(() => {
    void fetchSessions();
    // Auto-scan on page mount (silent, no loading spinner)
    void scanSessions().catch(() => {}).then(() => fetchSessions());
  }, [fetchSessions]);

  const handleSearch = async (): Promise<void> => {
    if (!query.trim()) {
      void fetchSessions();
      return;
    }
    setLoading(true);
    try {
      const results = await searchSessions(query);
      setSessions(results);
    } catch (e) {
      addToast("error", t("sessions.searchError", "Search failed"));
      console.error("[SessionPage] search failed:", e);
    } finally {
      setLoading(false);
    }
  };

  const handleScan = async (): Promise<void> => {
    setScanning(true);
    try {
      await scanSessions();
      await fetchSessions();
      addToast("success", t("sessions.scanSuccess", "Scan completed"));
    } catch (e) {
      addToast("error", t("sessions.scanError", "Scan failed"));
      console.error("[SessionPage] scan failed:", e);
    } finally {
      setScanning(false);
    }
  };

  const handleSelect = async (session: SessionMeta): Promise<void> => {
    setSelectedId(session.id);
    setSelectedSession(session);
    try {
      const msgs = await getSessionMessages(session.id);
      setMessages(msgs);
    } catch (e) {
      addToast("error", t("sessions.loadMessagesError", "Failed to load messages"));
      console.error("[SessionPage] load messages failed:", e);
      setMessages([]);
    }
  };

  const [copiedId, setCopiedId] = useState<string | null>(null);

  const handleResume = async (session: SessionMeta): Promise<void> => {
    try {
      await resumeSession(session.id);
      setCopiedId(session.id);
      addToast("success", t("sessions.resumeSuccess", "Resume command copied"));
      setTimeout(() => setCopiedId(null), 2000);
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      addToast("error", t("sessions.resumeError", "Failed to copy resume command"));
      console.error("[SessionPage] resume failed:", msg);
    }
  };

  const handleDelete = async (session: SessionMeta): Promise<void> => {
    setDeleteConfirmId(session.id);
  };

  const confirmDelete = async (session: SessionMeta): Promise<void> => {
    setDeleteConfirmId(null);
    try {
      await deleteSessions([session.id]);
      setSessions(prev => prev.filter(s => s.id !== session.id));
      setSelectedId(null);
      setMessages([]);
      addToast("success", t("sessions.deleteSuccess", "Session deleted"));
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      addToast("error", t("sessions.deleteError", "Failed to delete session"));
      console.error("[SessionPage] delete failed:", msg);
    }
  };

  // Extract all unique tags from sessions
  const allTags = [...new Set(sessions.flatMap(s => {
    try { return JSON.parse(s.tags ?? "[]") as string[]; } catch { return []; }
  }))].sort();

  // Filter & group sessions
  let filteredSessions =
    agentFilter === "All"
      ? sessions
      : sessions.filter((s) => s.agentType === agentFilter);
  if (projectFilter) {
    filteredSessions = filteredSessions.filter((s) => projectDisplayName(s.projectPath) === projectFilter);
  }
  if (tagFilter) {
    filteredSessions = filteredSessions.filter(s => {
      try { return (JSON.parse(s.tags ?? "[]") as string[]).includes(tagFilter); } catch { return false; }
    });
  }
  const timeGroups = groupByTime(filteredSessions);
  const groupEntries = (
    [
      { label: t("sessions.today"), sessions: timeGroups.today },
      { label: t("sessions.yesterday"), sessions: timeGroups.yesterday },
      { label: t("sessions.thisWeek"), sessions: timeGroups.thisWeek },
      { label: t("sessions.older"), sessions: timeGroups.older },
    ] as const
  ).filter((g) => g.sessions.length > 0);

  const agentStats = ALL_AGENTS.map((agent) => ({
    agent,
    count: sessions.filter((s) => s.agentType === agent).length,
    messages: sessions.filter((s) => s.agentType === agent).reduce((sum, s) => sum + (s.messageCount ?? 0), 0),
  })).filter((a) => a.count > 0);

  // Project list for filter tabs
  const projectList = [...new Set(sessions.map((s) => projectDisplayName(s.projectPath)))].sort();

  return (
    <div className="space-y-6">
      {/* Per-Agent Stats Bar */}
      <div className="flex items-center gap-4 overflow-x-auto rounded-lg border border-slate-800 bg-slate-900/80 px-5 py-3">
        {agentStats.map(({ agent, count, messages }) => (
          <div key={agent} className="text-center shrink-0">
            <p className="text-xs text-slate-500">{agent === "ClaudeCode" ? "Claude" : agent}</p>
            <p className="text-lg font-bold tabular-nums text-slate-200">{count}</p>
            <p className="text-xs text-slate-600">{messages > 999 ? (messages/1000).toFixed(1)+"K" : messages} msgs</p>
          </div>
        ))}
      </div>

      {/* Scan Button */}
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
        <button
          onClick={handleSearch}
          className="rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-brand-700"
        >
          {t("sessions.searchButton")}
        </button>
      </div>

      {/* Agent Filter Tabs */}
      <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
        <button
          onClick={() => setAgentFilter("All")}
          className={`rounded-full px-3 py-1 text-xs whitespace-nowrap transition-colors ${
            agentFilter === "All"
              ? "bg-brand-500 text-white"
              : "bg-slate-800 text-slate-400 hover:bg-slate-700"
          }`}
        >
          {t("sessions.allAgents")}
        </button>
        {ALL_AGENTS.map((agent) => (
          <button
            key={agent}
            onClick={() => setAgentFilter(agent)}
            className={`rounded-full px-3 py-1 text-xs whitespace-nowrap transition-colors ${
              agentFilter === agent
                ? "bg-brand-500 text-white"
                : "bg-slate-800 text-slate-400 hover:bg-slate-700"
            }`}
          >
            {agent === "ClaudeCode"
              ? "Claude"
              : agent === "GeminiCli"
                ? "Gemini"
                : agent}
          </button>
        ))}
      </div>

      {/* Project Filter */}
      <select
        value={projectFilter}
        onChange={(e) => setProjectFilter(e.target.value)}
        className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs text-slate-300 focus:border-brand-500 focus:outline-none"
      >
        <option value="">All Projects ({sessions.length})</option>
        {projectList.map((p) => (
          <option key={p} value={p}>{p} ({sessions.filter(s => projectDisplayName(s.projectPath) === p).length})</option>
        ))}
      </select>

      {/* Tag Filter */}
      {allTags.length > 0 && (
        <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
          <button onClick={() => setTagFilter("")}
            className={`rounded-full px-3 py-1 text-xs whitespace-nowrap ${tagFilter === "" ? "bg-brand-500 text-white" : "bg-slate-800 text-slate-400 hover:bg-slate-700"}`}>
            All
          </button>
          {allTags.map(tag => (
            <button key={tag} onClick={() => setTagFilter(tag)}
              className={`rounded-full px-3 py-1 text-xs whitespace-nowrap ${tagFilter === tag ? "bg-brand-500 text-white" : "bg-slate-800 text-slate-400 hover:bg-slate-700"}`}>
              {tag === "bug-fix" ? "🐛 bug-fix" : tag === "feature" ? "✨ feature" : tag === "refactor" ? "🔧 refactor" : tag === "discussion" ? "💬 discussion" : tag === "debug" ? "🐞 debug" : tag}
            </button>
          ))}
        </div>
      )}

      {/* Results */}
      <div className="grid gap-0 lg:grid-cols-5">
        {/* Session List */}
        <div className="lg:col-span-2 border border-slate-800 rounded-xl bg-slate-900/60 overflow-hidden">
          <div className="border-b border-slate-800 px-4 py-3">
            <p className="text-xs font-medium text-slate-400">
              {t("sessions.count", { count: filteredSessions.length })}
            </p>
          </div>

          {loading ? (
            <div className="flex items-center justify-center py-12">
              <MessageSquareText className="h-5 w-5 animate-pulse text-slate-400" />
            </div>
          ) : filteredSessions.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-12 text-slate-500">
              <MessageSquareText className="mb-3 h-8 w-8" />
              <p className="text-sm">{t("sessions.noSessions")}</p>
              <p className="text-xs">{t("sessions.noSessionsHint")}</p>
            </div>
          ) : (
            <div className="overflow-y-auto max-h-[60vh]">
              {groupEntries.map((group) => (
                <div key={group.label}>
                  <p className="text-xs text-slate-500 px-4 py-1.5 bg-slate-900/80 border-b border-slate-800/30">
                    {group.label}
                  </p>
                  <div className="divide-y divide-slate-800/50">
                    {group.sessions.map((s) => (
                      <div
                        key={s.id}
                        className={`w-full px-4 py-3 text-left transition-colors hover:bg-slate-800/40 cursor-pointer ${
                          selectedId === s.id ? "bg-slate-800/60" : ""
                        }`}
                      >
                        <div className="flex items-center justify-between">
                          <span className="text-xs font-medium">
                            {t(`agents.types.${s.agentType}`)}
                          </span>
                          <div className="flex items-center gap-1">
                            {s.agentType === "ClaudeCode" && (
                              <span onClick={(e) => { e.stopPropagation(); void handleResume(s); }} className="text-brand-400 hover:text-brand-300 cursor-pointer" title="Copy resume command">
                                {copiedId === s.id ? <span className="text-xs text-emerald-400">Copied!</span> : <Play size={14} />}
                              </span>
                            )}
                            {deleteConfirmId === s.id ? (
                              <span className="flex items-center gap-1">
                                <span className="text-xs text-red-400">Delete?</span>
                                <span onClick={(e) => { e.stopPropagation(); void confirmDelete(s); }} className="text-emerald-400 hover:text-emerald-300 cursor-pointer text-xs font-bold">Yes</span>
                                <span onClick={(e) => { e.stopPropagation(); setDeleteConfirmId(null); }} className="text-slate-400 hover:text-slate-300 cursor-pointer text-xs">No</span>
                              </span>
                            ) : (
                              <span onClick={(e) => { e.stopPropagation(); void handleDelete(s); }} className="text-red-400 hover:text-red-300 cursor-pointer" title="Delete">
                                <Trash2 size={14} />
                              </span>
                            )}
                          </div>
                          <ChevronRight className="h-3.5 w-3.5 text-slate-600" />
                        </div>
                        <div onClick={() => handleSelect(s)}>
                        <p className="mt-1 text-sm leading-tight truncate">
                          {s.summary ?? s.title ?? t("sessions.untitled")}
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
                              <span className="truncate">{projectDisplayName(s.projectPath)}</span>
                            </span>
                          )}
                        </div>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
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
                  {selectedSession?.summary ?? selectedSession?.title ?? t("sessions.untitled")}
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
