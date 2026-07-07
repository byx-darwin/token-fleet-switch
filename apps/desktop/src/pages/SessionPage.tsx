import { useTranslation } from "react-i18next";
import { useEffect, useState } from "react";
import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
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
  ACTIVE_AGENTS,
} from "../invoke";
import type { AgentType, SessionMeta, SessionMessage } from "../invoke";
import { useToast } from "../components/Toast";
import { Button } from "../components/ui/button";
import { Input } from "../components/ui/input";
import { Card } from "../components/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../components/ui/select";
import { Spinner } from "../components/Spinner";
import { EmptyState } from "../components/EmptyState";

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
  const tlds = ["-com-", "-org-", "-io-", "-cn-", "-dev-", "-ai-", "-app-"];
  let bestIdx = -1;
  for (const tld of tlds) {
    const idx = projectPath.lastIndexOf(tld);
    if (idx > bestIdx) bestIdx = idx;
  }
  if (bestIdx >= 0) {
    const tldLen =
      projectPath.substring(bestIdx).split("-").slice(0, 2).join("-").length +
      1;
    return projectPath.substring(bestIdx + tldLen);
  }
  const segs = projectPath.split("-").filter(Boolean);
  return segs.length >= 2
    ? segs.slice(-2).join("/")
    : (segs[0] ?? projectPath);
}

export default function SessionPage(): React.JSX.Element {
  const { t } = useTranslation();
  const { addToast } = useToast();
  const queryClient = useQueryClient();

  const [searchQuery, setSearchQuery] = useState("");
  const [submittedQuery, setSubmittedQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [agentFilter, setAgentFilter] = useState<AgentType | "All">("All");
  const [projectFilter, setProjectFilter] = useState("");
  const [tagFilter, setTagFilter] = useState("");
  const [selectedSession, setSelectedSession] = useState<SessionMeta | null>(
    null,
  );
  const [deleteConfirmId, setDeleteConfirmId] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // ── Queries ──────────────────────────────────────────────────────────

  const sessionsQuery = useQuery({
    queryKey: ["sessions", "list", submittedQuery] as const,
    queryFn: () => searchSessions(submittedQuery),
  });

  const sessions: SessionMeta[] = sessionsQuery.data ?? [];
  const sessionsFetching = sessionsQuery.isLoading || sessionsQuery.isFetching;

  const messagesQuery = useQuery({
    queryKey: ["sessions", "messages", selectedId] as const,
    queryFn: () => getSessionMessages(selectedId!),
    enabled: !!selectedId,
  });

  const messages: SessionMessage[] = messagesQuery.data ?? [];
  const messagesLoading = messagesQuery.isLoading;

  // Show error toast for messages query failures
  useEffect(() => {
    if (messagesQuery.isError && messagesQuery.error) {
      addToast(
        "error",
        t("sessions.loadMessagesError", "Failed to load messages"),
      );
      console.error(
        "[SessionPage] load messages failed:",
        messagesQuery.error,
      );
    }
    // Only fire when error state changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [messagesQuery.isError]);

  // ── Mutations ────────────────────────────────────────────────────────

  const scanMutation = useMutation({
    mutationFn: () => scanSessions(),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sessions"] });
    },
  });

  const resumeMutation = useMutation({
    mutationFn: (id: string) => resumeSession(id),
    onSuccess: (_data, id) => {
      setCopiedId(id);
      addToast(
        "success",
        t("sessions.resumeSuccess", "Resume command copied"),
      );
      setTimeout(() => setCopiedId(null), 2000);
    },
    onError: (e: unknown) => {
      const msg = e instanceof Error ? e.message : String(e);
      addToast(
        "error",
        t("sessions.resumeError", "Failed to copy resume command"),
      );
      console.error("[SessionPage] resume failed:", msg);
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (session: SessionMeta) => deleteSessions([session.id]),
    onSuccess: (_data, session) => {
      if (selectedId === session.id) {
        setSelectedId(null);
        setSelectedSession(null);
      }
      void queryClient.invalidateQueries({ queryKey: ["sessions"] });
      addToast("success", t("sessions.deleteSuccess", "Session deleted"));
    },
    onError: (e: unknown) => {
      const msg = e instanceof Error ? e.message : String(e);
      addToast(
        "error",
        t("sessions.deleteError", "Failed to delete session"),
      );
      console.error("[SessionPage] delete failed:", msg);
    },
  });

  // Auto-scan on mount (silent, no loading spinner)
  useEffect(() => {
    scanMutation.mutate();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // ── Handlers ─────────────────────────────────────────────────────────

  const handleSearch = (): void => {
    setSubmittedQuery(searchQuery.trim());
  };

  const handleScan = (): void => {
    scanMutation.mutate(undefined, {
      onSuccess: () => {
        addToast("success", t("sessions.scanSuccess", "Scan completed"));
      },
      onError: (e) => {
        addToast("error", t("sessions.scanError", "Scan failed"));
        console.error("[SessionPage] scan failed:", e);
      },
    });
  };

  const handleSelect = (session: SessionMeta): void => {
    setSelectedId(session.id);
    setSelectedSession(session);
  };

  const handleDelete = (session: SessionMeta): void => {
    setDeleteConfirmId(session.id);
  };

  const confirmDelete = (session: SessionMeta): void => {
    setDeleteConfirmId(null);
    deleteMutation.mutate(session);
  };

  const handleCancelDelete = (): void => {
    setDeleteConfirmId(null);
  };

  // ── Derived Data ─────────────────────────────────────────────────────

  // Extract all unique tags from sessions
  const allTags = [
    ...new Set(
      sessions.flatMap((s) => {
        try {
          return JSON.parse(s.tags ?? "[]") as string[];
        } catch {
          return [];
        }
      }),
    ),
  ].sort();

  // Filter sessions
  let filteredSessions =
    agentFilter === "All"
      ? sessions
      : sessions.filter((s) => s.agentType === agentFilter);
  if (projectFilter) {
    filteredSessions = filteredSessions.filter(
      (s) => projectDisplayName(s.projectPath) === projectFilter,
    );
  }
  if (tagFilter) {
    filteredSessions = filteredSessions.filter((s) => {
      try {
        return (JSON.parse(s.tags ?? "[]") as string[]).includes(tagFilter);
      } catch {
        return false;
      }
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
    messages: sessions
      .filter((s) => s.agentType === agent)
      .reduce((sum, s) => sum + (s.messageCount ?? 0), 0),
  })).filter((a) => a.count > 0);

  // Project list for filter
  const projectList = [
    ...new Set(sessions.map((s) => projectDisplayName(s.projectPath))),
  ].sort();

  return (
    <div className="space-y-6">
      {/* Per-Agent Stats Bar */}
      <div className="flex items-center gap-4 overflow-x-auto rounded-lg border border-border bg-card px-5 py-3">
        {agentStats.map(({ agent, count, messages }) => (
          <div key={agent} className="shrink-0 text-center">
            <p className="text-xs text-muted-foreground">
              {agent === "ClaudeCode" ? "Claude" : agent}
            </p>
            <p className="text-lg font-bold tabular-nums text-foreground">
              {count}
            </p>
            <p className="text-xs text-muted-foreground">
              {messages > 999
                ? `${(messages / 1000).toFixed(1)}K`
                : messages}{" "}
              msgs
            </p>
          </div>
        ))}
      </div>

      {/* Scan Button */}
      <div className="flex items-center justify-end">
        <Button
          onClick={handleScan}
          disabled={scanMutation.isPending}
          variant="default"
        >
          <RefreshCw
            className={`h-4 w-4 ${scanMutation.isPending ? "animate-spin" : ""}`}
          />
          {scanMutation.isPending
            ? t("sessions.scanning")
            : t("sessions.scan")}
        </Button>
      </div>

      {/* Search Bar */}
      <div className="flex gap-3">
        <div className="relative flex-1">
          <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            type="text"
            placeholder={t("sessions.search")}
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleSearch()}
            className="pl-10"
          />
        </div>
        <Button onClick={handleSearch} variant="default">
          {t("sessions.searchButton")}
        </Button>
      </div>

      {/* Agent Filter Tabs */}
      <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
        <Button
          onClick={() => setAgentFilter("All")}
          variant={agentFilter === "All" ? "default" : "ghost"}
          size="xs"
        >
          {t("sessions.allAgents")}
        </Button>
        {ALL_AGENTS.map((agent) => (
          <Button
            key={agent}
            onClick={() => setAgentFilter(agent)}
            variant={agentFilter === agent ? "default" : "ghost"}
            size="xs"
          >
            {agent === "ClaudeCode"
              ? "Claude"
              : agent === "GeminiCli"
                ? "Gemini"
                : agent}
          </Button>
        ))}
      </div>

      {/* Project Filter */}
      <Select value={projectFilter} onValueChange={setProjectFilter}>
        <SelectTrigger className="w-auto min-w-[180px]">
          <SelectValue placeholder="All Projects" />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="">
            {t("sessions.allAgents")} ({sessions.length})
          </SelectItem>
          {projectList.map((p) => (
            <SelectItem key={p} value={p}>
              {p} (
              {
                sessions.filter(
                  (s) => projectDisplayName(s.projectPath) === p,
                ).length
              }
              )
            </SelectItem>
          ))}
        </SelectContent>
      </Select>

      {/* Tag Filter */}
      {allTags.length > 0 && (
        <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
          <Button
            onClick={() => setTagFilter("")}
            variant={tagFilter === "" ? "default" : "ghost"}
            size="xs"
          >
            All
          </Button>
          {allTags.map((tag) => (
            <Button
              key={tag}
              onClick={() => setTagFilter(tag)}
              variant={tagFilter === tag ? "default" : "ghost"}
              size="xs"
            >
              {tag === "bug-fix"
                ? "\u{1F41B} bug-fix"
                : tag === "feature"
                  ? "\u{2728} feature"
                  : tag === "refactor"
                    ? "\u{1F527} refactor"
                    : tag === "discussion"
                      ? "\u{1F4AC} discussion"
                      : tag === "debug"
                        ? "\u{1F41E} debug"
                        : tag}
            </Button>
          ))}
        </div>
      )}

      {/* Results */}
      <div className="grid gap-0 lg:grid-cols-5">
        {/* Session List */}
        <Card className="lg:col-span-2 rounded-xl overflow-hidden" size="sm">
          <div className="border-b border-border px-4 py-3">
            <p className="text-xs font-medium text-muted-foreground">
              {t("sessions.count", { count: filteredSessions.length })}
            </p>
          </div>

          {sessionsFetching && sessions.length === 0 ? (
            <div className="flex items-center justify-center py-12">
              <Spinner />
            </div>
          ) : filteredSessions.length === 0 ? (
            <EmptyState
              icon={MessageSquareText}
              title={t("sessions.noSessions")}
              description={t("sessions.noSessionsHint")}
            />
          ) : (
            <div className="overflow-y-auto max-h-[60vh]">
              {groupEntries.map((group) => (
                <div key={group.label}>
                  <p className="border-b border-border/30 bg-muted/50 px-4 py-1.5 text-xs text-muted-foreground">
                    {group.label}
                  </p>
                  <div className="divide-y divide-border/50">
                    {group.sessions.map((s) => (
                      <div
                        key={s.id}
                        className={`w-full px-4 py-3 text-left transition-colors hover:bg-accent/40 cursor-pointer ${
                          selectedId === s.id ? "bg-accent/60" : ""
                        }`}
                      >
                        <div className="flex items-center justify-between">
                          <span className="text-xs font-medium">
                            {t(`agents.types.${s.agentType}`)}
                          </span>
                          <div className="flex items-center gap-1">
                            {s.agentType === "ClaudeCode" && (
                              <span
                                onClick={(e) => {
                                  e.stopPropagation();
                                  resumeMutation.mutate(s.id);
                                }}
                                className="cursor-pointer text-primary hover:text-primary/80"
                                title="Copy resume command"
                              >
                                {copiedId === s.id ? (
                                  <span className="text-xs text-emerald-400">
                                    Copied!
                                  </span>
                                ) : (
                                  <Play size={14} />
                                )}
                              </span>
                            )}
                            {deleteConfirmId === s.id ? (
                              <span className="flex items-center gap-1">
                                <span className="text-xs text-destructive">
                                  Delete?
                                </span>
                                <span
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    confirmDelete(s);
                                  }}
                                  className="cursor-pointer text-xs font-bold text-emerald-400 hover:text-emerald-300"
                                >
                                  Yes
                                </span>
                                <span
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    handleCancelDelete();
                                  }}
                                  className="cursor-pointer text-xs text-muted-foreground hover:text-foreground"
                                >
                                  No
                                </span>
                              </span>
                            ) : (
                              <span
                                onClick={(e) => {
                                  e.stopPropagation();
                                  handleDelete(s);
                                }}
                                className="cursor-pointer text-destructive hover:text-destructive/80"
                                title="Delete"
                              >
                                <Trash2 size={14} />
                              </span>
                            )}
                          </div>
                          <ChevronRight className="h-3.5 w-3.5 text-muted-foreground" />
                        </div>
                        <div onClick={() => handleSelect(s)}>
                          <p className="mt-1 text-sm leading-tight truncate">
                            {s.summary ?? s.title ?? t("sessions.untitled")}
                          </p>
                          <div className="mt-1.5 flex items-center gap-3 text-xs text-muted-foreground">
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
                                <span className="truncate">
                                  {projectDisplayName(s.projectPath)}
                                </span>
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
        </Card>

        {/* Conversation Panel */}
        <Card className="lg:col-span-3 overflow-hidden lg:ml-[-1px] lg:rounded-l-none" size="sm">
          <div className="border-b border-border px-4 py-3">
            <p className="text-xs font-medium text-muted-foreground">
              {t("sessions.preview")}
            </p>
          </div>

          {!selectedId ? (
            <EmptyState
              icon={MessageSquareText}
              title={t("sessions.selectToPreview")}
            />
          ) : messagesLoading ? (
            <div className="flex items-center justify-center py-16">
              <Spinner />
            </div>
          ) : messages.length > 0 ? (
            <div className="flex h-[60vh] flex-col">
              {/* Session Header */}
              <div className="shrink-0 border-b border-border/50 bg-muted/50 px-4 py-3">
                <h3 className="text-base font-semibold">
                  {selectedSession?.summary ??
                    selectedSession?.title ??
                    t("sessions.untitled")}
                </h3>
                <p className="text-xs text-muted-foreground">
                  {selectedSession
                    ? t(`agents.types.${selectedSession.agentType}`)
                    : ""}{" "}
                  &middot; {messages.length} {t("sessions.messages")}
                </p>
              </div>

              {/* Messages List */}
              <div className="flex-1 overflow-y-auto p-4 space-y-3">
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
                            ? "border-primary/30 bg-primary/10"
                            : "border-border bg-card/80"
                        }`}
                      >
                        <div className="mb-1.5 flex items-center justify-between gap-2">
                          <span
                            className={`text-xs font-semibold ${
                              isUser ? "text-primary" : "text-muted-foreground"
                            }`}
                          >
                            {isUser
                              ? t("sessions.you")
                              : t("sessions.assistant")}
                          </span>
                          <span className="text-xs text-muted-foreground">
                            {formatDate(msg.timestamp)}
                          </span>
                        </div>
                        <p className="whitespace-pre-wrap break-words text-sm text-foreground">
                          {msg.content}
                        </p>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          ) : (
            <div className="flex items-center justify-center py-16 text-muted-foreground">
              <Clock className="h-5 w-5 animate-pulse" />
            </div>
          )}
        </Card>
      </div>
    </div>
  );
}
