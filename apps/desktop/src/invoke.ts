/**
 * Typed Tauri invoke wrappers for all backend commands.
 *
 * Each function wraps `invoke` from `@tauri-apps/api/core` and returns
 * strongly-typed responses. All commands return `Promise<T>`.
 */

import { invoke as tauriInvoke } from "@tauri-apps/api/core";

/** Tauri invoke, no mock fallback — errors surface directly */
async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const result = await tauriInvoke<T>(cmd, args);
  if (cmd === "list_providers" || cmd === "list_models" || cmd === "list_channel_models") {
    console.warn(`[invoke] ${cmd}:`, Array.isArray(result) ? result.length : typeof result);
  }
  return result;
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
  | "Pi"
  | "Codex"
  | "Openclaw";

/** Active agent list shown in UI tabs. Single source of truth. */
export const ACTIVE_AGENTS: AgentType[] = [
  "ClaudeCode",
  "Codex",
  "OpenCode",
  "Openclaw",
  "Hermes",
];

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
  priceInput: number;
  priceOutput: number;
  currency: string;
  contextWindow: number;
  createdAt: string;
  channelCount: number;
}

export interface Channel {
  id: string;
  name: string;
  apiKeyRef: string;
  baseUrl: string;
  protocol: Protocol;
  protocols: string;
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

export interface ChannelModelBinding {
  channelId: string;
  modelId: string;
  upstreamName: string;
  protocols: string;
  priceInput: number;
  priceOutput: number;
  currency: string;
}

export interface ChannelMapping {
  clientModel: string;
  upstreamName: string;
  channelId: string;
}

export interface AgentConfigSummary {
  agentType: string;
  displayName: string;
  hooksInstalled: boolean;
  projectCount: number;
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
  summary?: string;
  tags?: string;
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
  totalRequests: number;
  avgCostPerRequest: number;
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

export interface ModelCostRecord {
  id: string;
  channelId: string;
  project: string;
  userId: string;
  agentType: string;
  upstreamChannel: string;
  inputTokens: number;
  outputTokens: number;
  beforeTokens: number;
  afterTokens: number;
  cost: number;
  schemaSavedTokens: number;
  responseSavedTokens: number;
  rtkSavedTokens: number;
  timestamp: string;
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

/** A single message within a session conversation. */
export interface SessionMessage {
  role: string;
  content: string;
  timestamp: string;
}

// ── Additional Types ─────────────────────────────────────────────────────────

export interface ScannedSession {
  agentType: string;
  externalId: string;
  title: string;
  projectPath: string;
  filePath: string;
  messageCount: number;
  lastActiveAt: string;
  summary?: string;
  tags?: string;
}

export interface ConnectionTestResult {
  success: boolean;
  latencyMs: number;
  message: string;
}

export interface CliDependency {
  name: string;
  installed: boolean;
  version?: string;
  required: boolean;
}

// ── TimeRange ────────────────────────────────────────────────────────────────

export interface TimeRange {
  start: string; // ISO 8601
  end: string; // ISO 8601
}

// ── Health Command Wrappers ──────────────────────────────────────────────────

/** Fetch the global channel health overview. */
export async function getHealthStatus(): Promise<HealthOverview> {
  return invoke<HealthOverview>("get_health_status");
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

/** Update a provider's name. */
export async function updateProvider(id: string, name: string): Promise<Provider> {
  return invoke<Provider>("update_provider", { id, name });
}

/** Delete a provider by ID. */
export async function deleteProvider(id: string): Promise<void> {
  return invoke<void>("delete_provider", { id });
}

// ── Model Commands ───────────────────────────────────────────────────────────

/** Delete a model by ID. */
export async function deleteModel(id: string): Promise<void> {
  return invoke<void>("delete_model", { id });
}

/** List all models, optionally filtered by provider. */
/** List models. When `availableOnly` is true, only returns models with channel bindings. */
export async function listModels(providerId?: string, availableOnly?: boolean): Promise<Model[]> {
  return invoke<Model[]>("list_models", { providerId: providerId ?? null, availableOnly: availableOnly ?? null });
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

/** Update an existing model's metadata. */
export async function updateModel(
  id: string,
  args: {
    clientName?: string;
    priceInput?: number;
    priceOutput?: number;
    currency?: string;
    contextWindow?: number;
  },
): Promise<Model> {
  return invoke<Model>("update_model", { id, ...args });
}

// ── Channel Commands ─────────────────────────────────────────────────────────

/** List all channels, optionally filtered by model. */
export async function listChannels(modelId?: string): Promise<Channel[]> {
  return invoke<Channel[]>("list_channels", { modelId: modelId ?? null });
}

/** Create a new channel. */
export async function createChannel(input: {
  modelId?: string;
  name: string;
  baseUrl: string;
  apiKey?: string;
  protocol: Protocol;
  protocols?: string;
  billingType: BillingType;
  priority: number;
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
  apiKeyRef?: string;
  baseUrl?: string;
  billingType?: BillingType;
  protocols?: string;
}): Promise<Channel> {
  return invoke<Channel>("update_channel", input);
}

/** Delete a channel by ID. */
export async function deleteChannel(id: string): Promise<void> {
  return invoke<void>("delete_channel", { id });
}

/** List channel-model bindings, optionally filtered by channel. */
export async function listChannelModels(channelId?: string): Promise<ChannelModelBinding[]> {
  return invoke<ChannelModelBinding[]>("list_channel_models", { channelId: channelId ?? null });
}

/** Update a channel-model binding's pricing or protocols. */
export async function updateChannelModel(input: {
  channelId: string;
  modelId: string;
  priceInput?: number;
  priceOutput?: number;
  currency?: string;
  protocols?: string;
  upstreamName?: string;
}): Promise<ChannelModelBinding> {
  return invoke<ChannelModelBinding>("update_channel_model", input as Record<string, unknown>);
}

/** Delete a channel-model binding. */
export async function deleteChannelModel(channelId: string, modelId: string): Promise<void> {
  return invoke<void>("delete_channel_model", { channelId, modelId });
}

/** Create a new channel-model binding. */
export async function createChannelModel(input: {
  channelId: string;
  modelId: string;
  upstreamName: string;
  priceInput: number;
  priceOutput: number;
  currency: string;
  protocols: string;
  pricingJson?: string;
}): Promise<ChannelModelBinding> {
  return invoke<ChannelModelBinding>("create_channel_model", input as Record<string, unknown>);
}

// ── Cost Commands ────────────────────────────────────────────────────────────

/** Get real-time cost snapshot for a project. */
export async function getRealtimeCost(
  project: string,
): Promise<RealtimeCost> {
  return invoke<RealtimeCost>("get_realtime_cost", { project });
}

/** Get an aggregated project report. @param days — number of days to look back */
export async function getProjectReport(
  project: string,
  days: number,
): Promise<ProjectReport> {
  return invoke<ProjectReport>("get_project_report", { project, days });
}

/** Returns daily or hourly cost trend via Admin API. */
export async function getCostTrend(
  project: string,
  days: number,
  groupBy?: string,
): Promise<TrendPoint[]> {
  return invoke<TrendPoint[]>("get_cost_trend", { project, days, groupBy });
}

/** Get compression savings. @param days — number of days to look back */
export async function getCompressionSavings(
  project: string,
  days: number,
): Promise<CompressionSavingsReport> {
  return invoke<CompressionSavingsReport>("get_compression_savings", { project, days });
}

/** Get individual cost records for a specific model in a project. */
export async function getModelCostRecords(
  project: string,
  model: string,
  days: number,
): Promise<ModelCostRecord[]> {
  return invoke<ModelCostRecord[]>("get_model_cost_records", {
    project,
    model,
    days,
  });
}

// ── Switch Log Commands ──────────────────────────────────────────────────────

/** Get channel switch logs. */
/** Prune cost records older than N days. Returns count of deleted records. */
export async function pruneCostRecords(olderThanDays: number): Promise<number> {
  return invoke<number>("prune_cost_records", { olderThanDays });
}

/** Get database paths for the Settings About section. */
export async function getDbInfo(): Promise<{ dbPath: string; proxyDbPath: string }> {
  return invoke<{ dbPath: string; proxyDbPath: string }>("get_db_info");
}

/** Get the proxy auth token from Claude Code settings. */
export async function getProxyAuthToken(): Promise<string> {
  return invoke<string>("get_proxy_auth_token");
}

/** Test AI configuration connection. */
export async function testAiConnection(
  baseUrl: string,
  apiKey: string,
  model: string,
): Promise<{ success: boolean; status: number }> {
  return invoke<{ success: boolean; status: number }>("test_ai_connection", {
    baseUrl,
    apiKey,
    model,
  });
}

/** List distinct project paths that have cost records. */
export async function listProjects(): Promise<string[]> {
  return invoke<string[]>("list_projects");
}

export async function getSwitchLogs(
  limit?: number,
): Promise<SwitchLog[]> {
  return invoke<SwitchLog[]>("get_switch_logs", {
    limit: limit ?? 20,
  });
}

// ── Agent Config Commands ────────────────────────────────────────────────────

/** List all agent configurations (summary view grouped by agent type). */
export async function listAgentConfigs(): Promise<AgentConfigSummary[]> {
  return invoke<AgentConfigSummary[]>("list_agent_configs");
}

/** Run the four-layer environment check for an agent type. */
export async function checkEnvironment(
  agentType: AgentType,
): Promise<EnvCheckResult> {
  return invoke<EnvCheckResult>("check_environment", { agent: agentType });
}

// ── Session Commands ─────────────────────────────────────────────────────────

/** Full-text search across session titles. */
export async function searchSessions(
  query: string,
): Promise<SessionMeta[]> {
  return invoke<SessionMeta[]>("search_sessions", { query });
}

/** Get session messages by session ID. */
export async function getSessionMessages(
  sessionId: string,
): Promise<SessionMessage[]> {
  return invoke<SessionMessage[]>("get_session_messages", { sessionId });
}

/** Delete session records by ID. */
export async function deleteSessions(ids: string[]): Promise<boolean> {
  return invoke<boolean>("delete_sessions", { ids });
}

/** Resume a session (opens terminal for Claude Code). */
export async function resumeSession(sessionId: string): Promise<boolean> {
  return invoke<boolean>("resume_session", { sessionId });
}

/** Trigger a scan for new sessions on disk. */
export async function scanSessions(
  agent?: string,
): Promise<ScannedSession[]> {
  return invoke<ScannedSession[]>("scan_sessions", { agent: agent ?? null });
}

// ── Channel Management (supplemental) ────────────────────────────────────────

/** Reorder the channel priority chain for a model. */
export async function reorderChannels(
  modelId: string,
  channelIds: string[],
): Promise<boolean> {
  return invoke<boolean>("reorder_channels", { modelId, channelIds });
}

/** Test connectivity to a channel's upstream API. */
export async function testChannelConnection(
  id: string,
): Promise<ConnectionTestResult> {
  return invoke<ConnectionTestResult>("test_channel_connection", { id });
}

// ── Claude Config Commands ───────────────────────────────────────────────────

/** Response from reading or writing Claude settings. */
export interface ClaudeConfigResponse {
  mode: string; // "proxy" | "direct" | "none"
  env: Record<string, string>;
  proxyPort?: number;
  rawContent: string; // Full file content (token redacted)
}

/** Reads the current Claude Code `~/.claude/settings.json` configuration. */
export async function getClaudeCurrentSettings(): Promise<ClaudeConfigResponse> {
  return invoke<ClaudeConfigResponse>("get_claude_current_settings");
}

/** Applies proxy mode configuration to `~/.claude/settings.json`. */
export async function applyProxyConfig(
  model: string,
  defaultSonnetModel?: string,
  defaultOpusModel?: string,
  defaultHaikuModel?: string,
): Promise<ClaudeConfigResponse> {
  return invoke<ClaudeConfigResponse>("apply_proxy_config", {
    model,
    defaultSonnetModel: defaultSonnetModel ?? null,
    defaultOpusModel: defaultOpusModel ?? null,
    defaultHaikuModel: defaultHaikuModel ?? null,
  });
}

/** Applies direct connect mode to `~/.claude/settings.json`. */
export async function applyDirectConfig(
  channelId: string,
  model: string,
  defaultSonnetModel?: string,
  defaultOpusModel?: string,
  defaultHaikuModel?: string,
): Promise<ClaudeConfigResponse> {
  return invoke<ClaudeConfigResponse>("apply_direct_config", {
    channelId,
    model,
    defaultSonnetModel: defaultSonnetModel ?? null,
    defaultOpusModel: defaultOpusModel ?? null,
    defaultHaikuModel: defaultHaikuModel ?? null,
  });
}

/** Auth key synchronization status between Codex and the proxy. */
export type AuthKeyStatus = "not_configured" | "in_sync" | "out_of_sync" | "proxy_unavailable";

/** Codex current config from `~/.codex/config.toml`. */
export interface CodexCurrentConfig {
  exists: boolean;
  model: string | null;
  modelProvider: string | null;
  baseUrl: string | null;
  wireApi: string | null;
  requiresOpenaiAuth: boolean;
  authKeyStatus: AuthKeyStatus;
  raw: string;
}

/** Reads the current Codex `~/.codex/config.toml`. */
export async function getCodexConfig(): Promise<CodexCurrentConfig> {
  return invoke<CodexCurrentConfig>("get_codex_config");
}

/** Applies Codex configuration to `~/.codex/` and syncs model aliases. */
export async function applyCodexConfig(
  mode: "proxy" | "direct",
  model: string,
  channelId?: string,
  baseUrl?: string,
  apiKey?: string,
  aliases?: ModelAliasRequest[],
): Promise<string> {
  return invoke<string>("apply_codex_config", {
    mode,
    model,
    channelId: channelId ?? null,
    baseUrl: baseUrl ?? null,
    apiKey: apiKey ?? null,
    aliases: aliases ?? null,
  });
}

// ── Model Alias Commands ────────────────────────────────────────────────────

export interface ModelAlias {
  id: number;
  aliasName: string;
  targetModel: string;
  enabled: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface ModelAliasRequest {
  aliasName: string;
  targetModel: string;
  enabled?: boolean;
}

/** List all model alias mappings from Admin API. */
export async function listModelAliases(): Promise<ModelAlias[]> {
  return invoke<ModelAlias[]>("list_model_aliases");
}

/** Create or update a model alias mapping. */
export async function createModelAlias(request: ModelAliasRequest): Promise<ModelAlias> {
  return invoke<ModelAlias>("create_model_alias", { request });
}

/** Delete a model alias mapping by ID. */
export async function deleteModelAlias(id: number): Promise<void> {
  return invoke("delete_model_alias", { id });
}

/** Persisted agent config state (per agent + mode). */
export interface AgentConfigState {
  mode: string | null;
  channelId: string | null;
  model: string | null;
  haikuModel: string | null;
  sonnetModel: string | null;
  opusModel: string | null;
}

/** Loads agent config: DB first, fall back to agent local config file. */
export async function loadAgentConfig(
  agentType: string,
): Promise<AgentConfigState> {
  return invoke<AgentConfigState>("load_agent_config", { agentType });
}


// ── System Commands ──────────────────────────────────────────────────────────

/** Get the status of CLI dependencies (tokenless, rtk, etc.). */
export async function getCliDepsStatus(): Promise<CliDependency[]> {
  return invoke<CliDependency[]>("get_cli_deps_status");
}

/** Check which agent CLI binaries are installed on PATH. */
export async function checkAgentBinaries(): Promise<[string, boolean][]> {
  return invoke<[string, boolean][]>("check_agent_binaries");
}

/** Attempt to download/install CLI dependencies (tokenless, rtk). */
export async function downloadCliDeps(): Promise<string> {
  return invoke<string>("download_cli_deps");
}

// ── Proxy Commands ───────────────────────────────────────────────────────────

/** Proxy status response from backend. */
export interface ProxyStatus {
  running: boolean;
  port?: number;
  pid?: number;
  uptimeSecs?: number;
  healthyChannels?: number;
  totalChannels?: number;
  /** The proxy API key for /v1/* forwarding requests. */
  proxyKey?: string;
}

/** Start the embedded proxy server. */
export async function startProxy(dbPath?: string): Promise<ProxyStatus> {
  return invoke<ProxyStatus>("start_proxy", { dbPath: dbPath ?? null });
}

/** Stop the embedded proxy server. */
export async function stopProxy(): Promise<boolean> {
  return invoke<boolean>("stop_proxy");
}

/** Get the current embedded proxy server status. */
export async function getProxyStatus(): Promise<ProxyStatus> {
  return invoke<ProxyStatus>("get_proxy_status");
}

// ── Settings Commands ──────────────────────────────────────────────────────────

/** Get a persisted setting value by key. Returns the value string or null. */
export async function getSetting(key: string): Promise<string | null> {
  return invoke<string | null>("get_setting", { key });
}

/** Persist a key-value setting. */
export async function setSetting(key: string, value: string): Promise<boolean> {
  return invoke<boolean>("set_setting", { key, value });
}

// ── Version Commands ──────────────────────────────────────────────────────

/** Version status of a development tool. */
export interface ToolVersionStatus {
  tool: string;
  installed: boolean;
  currentVersion?: string;
  latestVersion?: string;
  needsUpgrade: boolean;
}

/** Result of checking for an app update. */
export interface UpdateCheckResult {
  available: boolean;
  currentVersion: string;
  latestVersion: string;
  releaseNotes?: string;
}

/** Get the current app version. */
export async function getCurrentAppVersion(): Promise<string> {
  return invoke<string>("get_current_app_version");
}

/** Check version status of a dev tool. */
export async function checkToolVersion(tool: string): Promise<ToolVersionStatus> {
  return invoke<ToolVersionStatus>("check_tool_version", { tool });
}

/** Upgrade a dev tool to latest version. */
export async function upgradeTool(tool: string): Promise<string> {
  return invoke<string>("upgrade_tool", { tool });
}

/** Check for app updates. */
export async function checkAppUpdate(): Promise<UpdateCheckResult> {
  return invoke<UpdateCheckResult>("check_app_update");
}

/** Install the available app update. */
export async function installAppUpdate(): Promise<void> {
  return invoke<void>("install_app_update");
}

/** Skip a specific update version. */
export async function skipUpdateVersion(version: string): Promise<void> {
  return invoke<void>("skip_update_version", { version });
}

// ── Exception Collector ──────────────────────────────────────────────

/** Check whether the `gh` CLI is installed. */
export async function checkGhInstalled(): Promise<boolean> {
  return invoke<boolean>("check_gh_installed");
}

/** Check whether `gh` CLI is installed AND authenticated (logged in). */
export async function checkGhAuthenticated(): Promise<boolean> {
  return invoke<boolean>("check_gh_authenticated");
}

/** Info for a monitored component. */
export interface ProjectInfo {
  component: string;
  github_repo: string;
  total_collected: number;
  total_reported: number;
  pending: number;
}

/** Get the list of all TokenFleet components with GitHub repos and stats. */
export async function getProjectList(): Promise<ProjectInfo[]> {
  return invoke<ProjectInfo[]>("get_project_list");
}

/** Manually trigger an exception scan + report cycle. */
export async function triggerExceptionScan(): Promise<string> {
  return invoke<string>("trigger_exception_scan");
}

/** Get current scan interval config. */
export async function getScanConfig(): Promise<{ enabled: boolean; scan_interval_secs: number }> {
  return invoke<{ enabled: boolean; scan_interval_secs: number }>("get_scan_config");
}

/** Set scan interval in seconds (minimum 30). */
export async function setScanInterval(secs: number): Promise<void> {
  return invoke<void>("set_scan_interval", { secs });
}

/** Enable or disable exception collection. */
export async function setExceptionCollectorEnabled(enabled: boolean): Promise<void> {
  return invoke<void>("set_exception_collector_enabled", { enabled });
}
