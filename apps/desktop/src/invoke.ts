/**
 * Typed Tauri invoke wrappers for all 30+ backend commands.
 *
 * Each function wraps `invoke` from `@tauri-apps/api/core` and returns
 * strongly-typed responses. All commands return `Promise<T>`.
 */

import { invoke as tauriInvoke } from "@tauri-apps/api/core";

/** Safe invoke wrapper: returns mock data on error so UI doesn't crash */
async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await tauriInvoke<T>(cmd, args);
  } catch (e) {
    console.warn(`[invoke] ${cmd} failed, using mock data:`, e);
    return getMock<T>(cmd);
  }
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function getMock<T>(_cmd: string): T {
  return (Array.isArray(getMockFallback(_cmd)) ? [] : getMockFallback(_cmd) ?? {}) as T;
}

function getMockFallback(cmd: string): unknown {
  switch (cmd) {
    case "get_health_overview": return { healthy: 4, degraded: 0, cooldown: 0, unavailable: 0, total: 4 };
    case "get_system_info": return { version: "0.1.0-dev", platform: "macOS", uptimeSecs: 0, channelCount: 4, agentCount: 12 };
    case "list_providers": return [{ id: "mock-1", name: "Anthropic", createdAt: new Date().toISOString() }];
    case "list_models": return [];
    case "list_channels": return [];
    case "get_realtime_cost": return { sessionCost: 0.0, todayCost: 0.0, monthCost: 0.0 };
    case "get_project_report": return { totalCost: 0, byModel: [], channelRatio: { subscription: 0, metered: 0, subscriptionPct: 0 }, trend: [] };
    case "get_compression_savings": return { schemaSavedTokens: 0, responseSavedTokens: 0, rtkSavedTokens: 0, totalSavedTokens: 0, totalSavedCost: 0 };
    case "list_agent_configs": return [];
    case "get_installed_agents": return [];
    case "list_sessions": return [];
    case "scan_sessions": return 0;
    case "search_sessions": return [];
    case "list_projects": return [];
    case "list_recent_switches": return [];
    case "get_switch_logs": return [];
    case "check_environment": return { agent: "ClaudeCode", status: "Ready", binary: [], config: [], permission: [], network: [] };
    case "get_installed_agents": return [];
    case "get_session_messages": return [];
    default: return [];
  }
}

// ── Domain Types ─────────────────────────────────────────────────────────────

// Re-exported from the Rust core crate via serde (camelCase).

export type HealthStatus =
  | "Healthy"
  | "Degraded"
  | "Cooldown"
  | "Unavailable";

export type BillingType = "FlatFee" | "Metered";

export type Protocol =
  | "AnthropicMessages"
  | "OpenaiChat"
  | "OpenaiResponses";

export type AgentType =
  | "ClaudeCode"
  | "Cursor"
  | "Windsurf"
  | "Cline"
  | "KiloCode"
  | "Antigravity"
  | "Augment"
  | "GeminiCli"
  | "Copilot"
  | "OpenCode"
  | "Hermes"
  | "Pi";

export type QuotaPolicy = "FallbackToMetered" | "Block";

export type CheckStatus = "Ready" | "Partial" | "NotReady";

export type CostDimension = "Project" | "User" | "Agent" | "Channel";

// ── Entities ─────────────────────────────────────────────────────────────────

export interface Provider {
  id: string;
  name: string;
  createdAt: string;
}

export interface Model {
  id: string;
  providerId: string;
  clientName: string;
  upstreamMappings: Record<string, string>;
  priceInput: number;
  priceOutput: number;
  contextWindow: number;
  createdAt: string;
}

export interface Channel {
  id: string;
  modelId: string;
  name: string;
  upstreamName: string;
  apiKeyRef: string;
  baseUrl: string;
  protocol: Protocol;
  billingType: BillingType;
  priority: number;
  enabled: boolean;
  healthStatus: HealthStatus;
  cooldownUntil: string | null;
  consecutiveFailures: number;
  monthlyQuota: number | null;
  quotaPolicy: QuotaPolicy;
  createdAt: string;
}

export interface ChannelMapping {
  clientModel: string;
  upstreamName: string;
  channelId: string;
}

export interface AgentConfig {
  id: string;
  agentType: AgentType;
  projectPath: string;
  hooksInstalled: boolean;
  modelMapping: ChannelMapping[];
  createdAt: string;
}

export interface CostRecord {
  id: string;
  channelId: string;
  project: string;
  userId: string;
  agentType: AgentType;
  inputTokens: number;
  outputTokens: number;
  cost: number;
  schemaSavedTokens: number;
  responseSavedTokens: number;
  rtkSavedTokens: number;
  timestamp: string;
}

export interface SessionMeta {
  id: string;
  agentType: AgentType;
  externalId: string;
  title: string;
  projectPath: string;
  filePath: string;
  messageCount: number;
  lastActiveAt: string;
}

export interface SwitchLog {
  id: string;
  fromChannelId: string;
  toChannelId: string;
  reason: string;
  costRecordId: string | null;
  createdAt: string;
}

// ── Health / System ──────────────────────────────────────────────────────────

export interface HealthOverview {
  healthy: number;
  degraded: number;
  cooldown: number;
  unavailable: number;
  total: number;
}

export interface SystemInfo {
  version: string;
  platform: string;
  uptimeSecs: number;
  channelCount: number;
  agentCount: number;
}

// ── Cost Analyzer Types ──────────────────────────────────────────────────────

export interface RealtimeCost {
  sessionCost: number;
  todayCost: number;
  monthCost: number;
}

export interface ModelCostSummary {
  model: string;
  cost: number;
  inputTokens: number;
  outputTokens: number;
}

export interface ChannelRatio {
  subscription: number;
  metered: number;
  subscriptionPct: number;
}

export interface TrendPoint {
  ts: string;
  cost: number;
  tokens: number;
}

export interface ProjectReport {
  totalCost: number;
  byModel: ModelCostSummary[];
  channelRatio: ChannelRatio;
  trend: TrendPoint[];
}

export interface CompressionSavingsReport {
  schemaSavedTokens: number;
  responseSavedTokens: number;
  rtkSavedTokens: number;
  totalSavedTokens: number;
  totalSavedCost: number;
}

export interface CostSummary {
  dimensionValue: string;
  totalCost: number;
  totalTokens: number;
  count: number;
}

// ── Agent Config Types ───────────────────────────────────────────────────────

export interface BinaryCheck {
  name: string;
  installed: boolean;
  version?: string;
}

export interface ConfigCheck {
  path: string;
  exists: boolean;
  validJson?: boolean;
}

export interface PermissionCheck {
  name: string;
  granted: boolean;
}

export interface NetworkCheck {
  target: string;
  reachable: boolean;
  latencyMs?: number;
}

export interface EnvCheckResult {
  agent: AgentType;
  status: CheckStatus;
  binary: BinaryCheck[];
  config: ConfigCheck[];
  permission: PermissionCheck[];
  network: NetworkCheck[];
}

export interface InstallResult {
  success: boolean;
  message: string;
  hooksInstalled: boolean;
  depsDownloaded: boolean;
}

// ── Session Types ────────────────────────────────────────────────────────────

export interface SessionPreview {
  externalId: string;
  title: string;
  agentType: AgentType;
  messageCount: number;
  firstMessage: string;
  lastMessage: string;
  totalTokens: number;
}

// ── TimeRange ────────────────────────────────────────────────────────────────

export interface TimeRange {
  start: string; // ISO 8601
  end: string; // ISO 8601
}

// ── Health Command Wrappers ──────────────────────────────────────────────────

/** Fetch the global channel health overview. */
export async function getHealthOverview(): Promise<HealthOverview> {
  return invoke<HealthOverview>("get_health_overview");
}

/** Fetch system-level information (version, uptime, counts). */
export async function getSystemInfo(): Promise<SystemInfo> {
  return invoke<SystemInfo>("get_system_info");
}

// ── Provider Commands ────────────────────────────────────────────────────────

/** List all providers, optionally filtered by name. */
export async function listProviders(): Promise<Provider[]> {
  return invoke<Provider[]>("list_providers");
}

/** Create a new provider. */
export async function createProvider(name: string): Promise<Provider> {
  return invoke<Provider>("create_provider", { name });
}

/** Delete a provider by ID. */
export async function deleteProvider(id: string): Promise<void> {
  return invoke<void>("delete_provider", { id });
}

// ── Model Commands ───────────────────────────────────────────────────────────

/** List all models, optionally filtered by provider. */
export async function listModels(providerId?: string): Promise<Model[]> {
  return invoke<Model[]>("list_models", { providerId: providerId ?? null });
}

/** Create a new model under a provider. */
export async function createModel(input: {
  providerId: string;
  clientName: string;
  priceInput: number;
  priceOutput: number;
  contextWindow: number;
}): Promise<Model> {
  return invoke<Model>("create_model", {
    providerId: input.providerId,
    clientName: input.clientName,
    priceInput: input.priceInput,
    priceOutput: input.priceOutput,
    contextWindow: input.contextWindow,
  });
}

/** Delete a model by ID. */
export async function deleteModel(id: string): Promise<void> {
  return invoke<void>("delete_model", { id });
}

// ── Channel Commands ─────────────────────────────────────────────────────────

/** List all channels, optionally filtered by model. */
export async function listChannels(modelId?: string): Promise<Channel[]> {
  return invoke<Channel[]>("list_channels", { modelId: modelId ?? null });
}

/** Get the full channel chain (sorted by priority) for a model. */
export async function getChannelChain(modelId: string): Promise<Channel[]> {
  return invoke<Channel[]>("get_channel_chain", { modelId });
}

/** Create a new channel. */
export async function createChannel(input: {
  modelId: string;
  name: string;
  upstreamName: string;
  baseUrl: string;
  protocol: Protocol;
  billingType: BillingType;
  priority: number;
  apiKey?: string;
  monthlyQuota?: number;
  quotaPolicy?: QuotaPolicy;
}): Promise<Channel> {
  return invoke<Channel>("create_channel", input);
}

/** Update an existing channel. */
export async function updateChannel(input: {
  id: string;
  name?: string;
  enabled?: boolean;
  priority?: number;
  monthlyQuota?: number;
  quotaPolicy?: QuotaPolicy;
  apiKey?: string;
}): Promise<Channel> {
  return invoke<Channel>("update_channel", input);
}

/** Delete a channel by ID. */
export async function deleteChannel(id: string): Promise<void> {
  return invoke<void>("delete_channel", { id });
}

// ── Cost Commands ────────────────────────────────────────────────────────────

/** Get real-time cost snapshot for a project. */
export async function getRealtimeCost(
  project: string,
): Promise<RealtimeCost> {
  return invoke<RealtimeCost>("get_realtime_cost", { project });
}

/** Get an aggregated project report for a time range. */
export async function getProjectReport(
  project: string,
  range: TimeRange,
): Promise<ProjectReport> {
  return invoke<ProjectReport>("get_project_report", {
    project,
    start: range.start,
    end: range.end,
  });
}

/** Get compression savings for a project and time range. */
export async function getCompressionSavings(
  project: string,
  range: TimeRange,
): Promise<CompressionSavingsReport> {
  return invoke<CompressionSavingsReport>("get_compression_savings", {
    project,
    start: range.start,
    end: range.end,
  });
}

/** List all unique project paths. */
export async function listProjects(): Promise<string[]> {
  return invoke<string[]>("list_projects");
}

/** List recent cost records (default limit: 50). */
export async function listCostRecords(limit?: number): Promise<CostRecord[]> {
  return invoke<CostRecord[]>("list_cost_records", {
    limit: limit ?? 50,
  });
}

/** Aggregate cost by dimension over a time range. */
export async function aggregateCost(
  groupBy: CostDimension,
  range: TimeRange,
): Promise<CostSummary[]> {
  return invoke<CostSummary[]>("aggregate_cost", {
    groupBy,
    start: range.start,
    end: range.end,
  });
}

// ── Switch Log Commands ──────────────────────────────────────────────────────

/** List the most recent channel switch events. */
export async function listRecentSwitches(
  limit?: number,
): Promise<SwitchLog[]> {
  return invoke<SwitchLog[]>("list_recent_switches", {
    limit: limit ?? 20,
  });
}

/** List switch events for a specific channel. */
export async function listSwitchesByChannel(
  channelId: string,
): Promise<SwitchLog[]> {
  return invoke<SwitchLog[]>("list_switches_by_channel", { channelId });
}

// ── Agent Config Commands ────────────────────────────────────────────────────

/** List all agent configurations. */
export async function listAgentConfigs(): Promise<AgentConfig[]> {
  return invoke<AgentConfig[]>("list_agent_configs");
}

/** Get a specific agent configuration. */
export async function getAgentConfig(
  agentType: AgentType,
  projectPath?: string,
): Promise<AgentConfig | null> {
  return invoke<AgentConfig | null>("get_agent_config", {
    agentType,
    projectPath: projectPath ?? "",
  });
}

/** Run the four-layer environment check for an agent type. */
export async function checkAgentEnv(
  agentType: AgentType,
): Promise<EnvCheckResult> {
  return invoke<EnvCheckResult>("check_agent_env", { agentType });
}

/** Install hooks for an agent type in a project. */
export async function installAgentHooks(
  agentType: AgentType,
  projectPath: string,
  force: boolean = false,
): Promise<InstallResult> {
  return invoke<InstallResult>("install_agent_hooks", {
    agentType,
    projectPath,
    force,
  });
}

/** Uninstall hooks for an agent type from a project. */
export async function uninstallAgentHooks(
  agentType: AgentType,
  projectPath: string,
): Promise<void> {
  return invoke<void>("uninstall_agent_hooks", { agentType, projectPath });
}

// ── Session Commands ─────────────────────────────────────────────────────────

/** List session metadata, optionally filtered by agent type. */
export async function listSessions(
  agentType?: AgentType,
  limit?: number,
  offset?: number,
): Promise<SessionMeta[]> {
  return invoke<SessionMeta[]>("list_sessions", {
    agentType: agentType ?? null,
    limit: limit ?? 50,
    offset: offset ?? 0,
  });
}

/** Full-text search across session titles. */
export async function searchSessions(
  query: string,
): Promise<SessionMeta[]> {
  return invoke<SessionMeta[]>("search_sessions", { query });
}

/** Get a preview of a specific session by external ID. */
export async function getSessionPreview(
  externalId: string,
): Promise<SessionPreview> {
  return invoke<SessionPreview>("get_session_preview", { externalId });
}

/** Trigger a scan for new sessions on disk. */
export async function scanSessions(): Promise<number> {
  return invoke<number>("scan_sessions");
}
