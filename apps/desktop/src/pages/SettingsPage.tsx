import { useEffect, useState, useCallback } from "react";
import { useTranslation } from "react-i18next";
import { useQueryClient } from "@tanstack/react-query";
import i18n from "../i18n";
import {
  useSettings,
  useSetSettings,
  useProxyAuthToken,
  useProxyStatus,
  useAppVersion,
  useTestAiConnection,
  usePruneCostRecords,
  useCheckAppUpdate,
  useInstallAppUpdate,
  useSkipUpdateVersion,
  useGhInstalled,
  useGhAuthenticated,
  useProjectList,
  useScanConfig,
  useSetScanInterval,
  useSetExceptionCollectorEnabled,
  useTriggerExceptionScan,
} from "../hooks/useSettings";
import { queryKeys } from "../hooks/queryKeys";
import { useModels } from "../hooks/useModels";
import type { ProjectInfo, UpdateCheckResult } from "../invoke";
import { Trash2, Wifi, Loader2 } from "lucide-react";
import { toast } from "sonner";
import { Button } from "../components/ui/button";
import { Input } from "../components/ui/input";
import { Label } from "../components/ui/label";
import { Checkbox } from "../components/ui/checkbox";
import { Switch } from "../components/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../components/ui/select";
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "../components/ui/card";
import { Spinner } from "../components/Spinner";
import InviteEntry from "../components/InviteEntry";

export default function SettingsPage(): React.JSX.Element {
  const { t } = useTranslation();

  // ── Queries ──────────────────────────────────────────────────────────
  const { data: settings, isLoading: settingsLoading, isError: settingsError, error: settingsErrorObj } = useSettings();
  const { data: models = [] } = useModels(undefined, true);
  const { data: proxyToken } = useProxyAuthToken();
  const { data: proxyStatus } = useProxyStatus();
  const { data: appVersion } = useAppVersion();

  // ── Mutations ────────────────────────────────────────────────────────
  const setSettingsMutation = useSetSettings();
  const testConnectionMutation = useTestAiConnection();
  const pruneMutation = usePruneCostRecords();
  const checkUpdateMutation = useCheckAppUpdate();
  const installUpdateMutation = useInstallAppUpdate();
  const skipUpdateMutation = useSkipUpdateVersion();

  // ── Local form state (editable before save) ──────────────────────────
  const [model, setModel] = useState("deepseek-v4-flash");
  const [maxTokens, setMaxTokens] = useState("100");
  const [autoSummary, setAutoSummary] = useState(false);
  const [summaryLang, setSummaryLang] = useState("zh");
  const [retentionDays, setRetentionDays] = useState(90);
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [language, setLanguage] = useState<"zh" | "en">("zh");
  const [exchangeRate, setExchangeRate] = useState("7.25");
  const [proxyPort, setProxyPort] = useState<number>(11837);
  const [updateAvailable, setUpdateAvailable] = useState(false);
  const [updateVersion, setUpdateVersion] = useState("");
  const [updateNotes, setUpdateNotes] = useState("");
  const [lastCheckTime, setLastCheckTime] = useState<string | null>(null);
  const [testResult, setTestResult] = useState<string | null>(null);

  // Sync form state from query result when settings load
  useEffect(() => {
    if (settings) {
      setModel(settings.aiSummaryModel);
      setMaxTokens(settings.aiMaxTokens);
      setAutoSummary(settings.aiAutoSummary);
      setSummaryLang(settings.aiSummaryLang);
      setRetentionDays(settings.dataRetentionDays);
      setTheme(settings.appTheme);
      setLanguage(settings.appLanguage);
      setExchangeRate(settings.appExchangeRate);
    }
  }, [settings]);

  // Apply theme class to documentElement on mount and when theme changes
  useEffect(() => {
    if (theme === "light") {
      document.documentElement.classList.remove("dark");
      document.documentElement.classList.add("light");
    } else {
      document.documentElement.classList.add("dark");
      document.documentElement.classList.remove("light");
    }
  }, [theme]);

  // Sync i18n language with loaded setting
  useEffect(() => {
    if (settings) {
      const currentLang = i18n.language ?? "zh";
      if (currentLang !== language) {
        setLanguage(currentLang as "zh" | "en");
      }
    }
  }, [settings, language]);

  // Sync proxy port from proxy status
  useEffect(() => {
    if (proxyStatus?.port) {
      setProxyPort(proxyStatus.port);
    }
  }, [proxyStatus]);

  // ── Handlers ─────────────────────────────────────────────────────────
  const handleSaveAI = useCallback(async (): Promise<void> => {
    try {
      await setSettingsMutation.mutateAsync({
        aiSummaryModel: model,
        aiMaxTokens: maxTokens,
        aiAutoSummary: autoSummary,
        aiSummaryLang: summaryLang,
        dataRetentionDays: retentionDays,
        appTheme: theme,
        appLanguage: language,
        appExchangeRate: exchangeRate,
      });
      toast.success(t("settings.saved"));
    } catch (e: unknown) {
      toast.error(
        `Save failed: ${e instanceof Error ? e.message : String(e)}`,
      );
    }
  }, [model, maxTokens, autoSummary, summaryLang, retentionDays, theme, language, exchangeRate, setSettingsMutation, t]);

  const handleTestConnection = useCallback(async (): Promise<void> => {
    setTestResult(null);
    try {
      const result = await testConnectionMutation.mutateAsync({
        proxyPort,
        model,
      });
      const msg = result.success
        ? "✓ Connection successful"
        : `✗ HTTP ${result.status}`;
      setTestResult(msg);
      if (result.success) {
        toast.success(msg);
      } else {
        toast.error(msg);
      }
    } catch (e: unknown) {
      const msg = `✗ ${e instanceof Error ? e.message : String(e)}`;
      setTestResult(msg);
      toast.error(msg);
    }
  }, [testConnectionMutation, proxyPort, model]);

  const handlePrune = useCallback(async (): Promise<void> => {
    try {
      const deleted = await pruneMutation.mutateAsync(retentionDays);
      const msg = `Deleted ${deleted} records older than ${retentionDays} days`;
      toast.success(msg);
    } catch (e: unknown) {
      toast.error(`Prune failed: ${e instanceof Error ? e.message : String(e)}`);
    }
  }, [pruneMutation, retentionDays]);

  const handleThemeChange = useCallback(
    (t: "dark" | "light"): void => {
      setTheme(t);
      if (t === "light") {
        document.documentElement.classList.remove("dark");
        document.documentElement.classList.add("light");
      } else {
        document.documentElement.classList.add("dark");
        document.documentElement.classList.remove("light");
      }
    },
    [],
  );

  const handleLanguageChange = useCallback(
    (lang: "zh" | "en"): void => {
      setLanguage(lang);
      void i18n.changeLanguage(lang);
    },
    [],
  );

  const handleCheckUpdate = useCallback(async (): Promise<void> => {
    try {
      const result: UpdateCheckResult =
        await checkUpdateMutation.mutateAsync();
      setLastCheckTime(new Date().toLocaleString());
      if (result.available) {
        setUpdateAvailable(true);
        setUpdateVersion(result.latestVersion);
        setUpdateNotes(result.releaseNotes ?? "");
      } else {
        setUpdateAvailable(false);
        toast.success(t("settings.upToDate", "You're up to date!"));
      }
    } catch {
      // Silently handle check failure
    }
  }, [checkUpdateMutation, t]);

  const handleInstallUpdate = useCallback(async (): Promise<void> => {
    try {
      await installUpdateMutation.mutateAsync();
    } catch {
      // Handle install failure silently
    }
  }, [installUpdateMutation]);

  const handleSkipUpdate = useCallback(
    async (version: string): Promise<void> => {
      await skipUpdateMutation.mutateAsync(version);
      setUpdateAvailable(false);
    },
    [skipUpdateMutation],
  );

  // ── Derived data ─────────────────────────────────────────────────────
  const modelNames = models.map((m) => m.clientName).sort();
  const modelOptions =
    modelNames.length > 0 ? modelNames : [model];
  const displayProxyToken = proxyToken ?? "(loading...)";
  const displayAppVersion = appVersion ?? "...";
  const isSaving = setSettingsMutation.isPending;

  // ── Render ───────────────────────────────────────────────────────────
  if (settingsLoading) {
    return (
      <div className="flex items-center justify-center py-20">
        <Spinner />
      </div>
    );
  }

  if (settingsError) {
    return (
      <div className="flex flex-col items-center justify-center py-20 gap-3">
        <p className="text-sm text-red-400">
          {t("settings.loadError", "Failed to load settings")}
        </p>
        <p className="text-xs text-muted-foreground">
          {settingsErrorObj instanceof Error
            ? settingsErrorObj.message
            : String(settingsErrorObj)}
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      {/* AI Configuration */}
      <Card>
        <CardHeader>
          <CardTitle>{t("settings.aiConfig")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          {/* Proxy connection info */}
          <div className="rounded-lg border border-border bg-muted/30 p-3 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">
                {t("agents.currentPort")}
              </span>
              <span className="font-mono">{proxyPort}</span>
            </div>
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">
                {t("agents.currentToken")}
              </span>
              <span className="font-mono text-muted-foreground/60">
                {displayProxyToken}
              </span>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <Label className="text-xs text-muted-foreground">
                {t("settings.defaultModel")}
              </Label>
              <Select value={model} onValueChange={setModel}>
                <SelectTrigger className="w-full">
                  <SelectValue placeholder={model} />
                </SelectTrigger>
                <SelectContent>
                  {modelOptions.map((m) => (
                    <SelectItem key={m} value={m}>
                      {m}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label className="text-xs text-muted-foreground">
                {t("settings.maxTokens")}
              </Label>
              <Input
                type="number"
                value={maxTokens}
                onChange={(e) => setMaxTokens(e.target.value)}
                className="w-full"
              />
            </div>
          </div>

          <div className="flex items-center gap-3">
            <div className="flex items-center gap-2">
              <Checkbox
                id="auto-summary"
                checked={autoSummary}
                onCheckedChange={(checked) => setAutoSummary(checked as boolean)}
              />
              <Label htmlFor="auto-summary" className="text-xs text-muted-foreground cursor-pointer">
                {t("settings.autoSummary")}
              </Label>
            </div>
            <Button
              variant="outline"
              size="xs"
              onClick={() => void handleTestConnection()}
              disabled={testConnectionMutation.isPending}
            >
              {testConnectionMutation.isPending ? (
                <Loader2 className="h-3 w-3 animate-spin" />
              ) : (
                <Wifi className="h-3 w-3" />
              )}
              Test
            </Button>
            {testResult && (
              <span
                className={`text-xs ${
                  testResult.startsWith("✓")
                    ? "text-emerald-400"
                    : "text-red-400"
                }`}
              >
                {testResult}
              </span>
            )}
          </div>

          <div className="space-y-1.5">
            <Label className="text-xs text-muted-foreground">
              {t("settings.summaryLang")}
            </Label>
            <Select value={summaryLang} onValueChange={setSummaryLang}>
              <SelectTrigger className="w-32">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="zh">中文</SelectItem>
                <SelectItem value="en">English</SelectItem>
              </SelectContent>
            </Select>
          </div>

          <Button onClick={() => void handleSaveAI()} disabled={isSaving}>
            {isSaving
              ? t("settings.saving", "Saving...")
              : t("settings.save")}
          </Button>
        </CardContent>
      </Card>

      {/* Appearance */}
      <Card>
        <CardHeader>
          <CardTitle>
            {t("settings.appearance", "Appearance")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          {/* Theme */}
          <div className="space-y-2">
            <Label className="text-xs text-muted-foreground">
              {t("settings.theme", "Theme")}
            </Label>
            <div className="flex gap-2">
              {(["dark", "light"] as const).map((tVal) => (
                <Button
                  key={tVal}
                  variant="outline"
                  size="sm"
                  onClick={() => handleThemeChange(tVal)}
                  className={
                    theme === tVal
                      ? "border-primary bg-primary/10 text-primary"
                      : ""
                  }
                >
                  {tVal === "dark" ? "🌙 Dark" : "☀️ Light"}
                </Button>
              ))}
            </div>
          </div>

          {/* Language */}
          <div className="space-y-2">
            <Label className="text-xs text-muted-foreground">
              {t("settings.language", "Language")}
            </Label>
            <div className="flex gap-2">
              {(["zh", "en"] as const).map((l) => (
                <Button
                  key={l}
                  variant="outline"
                  size="sm"
                  onClick={() => handleLanguageChange(l)}
                  className={
                    language === l
                      ? "border-brand-500 bg-brand-500/10 text-brand-400"
                      : ""
                  }
                >
                  {l === "zh" ? "🇨🇳 中文" : "🇺🇸 English"}
                </Button>
              ))}
            </div>
          </div>

          {/* Currency */}
          <div className="space-y-2">
            <Label className="text-xs text-muted-foreground">
              {t("settings.currency", "Currency")}
            </Label>
            {language === "zh" ? (
              <div className="flex items-center gap-2 rounded-lg border border-border bg-muted/30 px-3 py-2">
                <span className="text-xs">
                  {t("settings.cnyLabel", "人民币 ¥ (CNY)")}
                </span>
              </div>
            ) : (
              <div className="space-y-2">
                <div className="flex items-center gap-2 rounded-lg border border-border bg-muted/30 px-3 py-2">
                  <span className="text-xs">
                    {t("settings.usdLabel", "Dollar $ (USD)")}
                  </span>
                </div>
                <div className="space-y-1.5">
                  <Label className="text-xs text-muted-foreground/60">
                    {t("settings.exchangeRate", "Exchange Rate")} (CNY → USD)
                  </Label>
                  <div className="flex items-center gap-2">
                    <Input
                      type="number"
                      value={exchangeRate}
                      onChange={(e) => setExchangeRate(e.target.value)}
                      step="0.01"
                      min="1"
                      max="20"
                      className="w-24"
                    />
                    <span className="text-xs text-muted-foreground/60">
                      ¥1 = $
                      {(1 / Number(exchangeRate || 7.25)).toFixed(4)}
                    </span>
                  </div>
                </div>
              </div>
            )}
          </div>
        </CardContent>
      </Card>

      {/* Data Retention */}
      <Card>
        <CardHeader>
          <CardTitle>{t("settings.dataRetention")}</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex items-end gap-4">
            <div className="space-y-1.5">
              <Label className="text-xs text-muted-foreground">
                {t("settings.keepDays")}
              </Label>
              <div className="flex items-center gap-2">
                <Input
                  type="number"
                  value={retentionDays}
                  onChange={(e) =>
                    setRetentionDays(Number(e.target.value))
                  }
                  min={1}
                  max={365}
                  className="w-24"
                />
                <span className="text-xs text-muted-foreground/60">
                  days
                </span>
              </div>
            </div>
            <Button
              variant="destructive"
              size="sm"
              onClick={() => void handlePrune()}
              disabled={pruneMutation.isPending}
            >
              <Trash2 className="h-3.5 w-3.5" />
              {pruneMutation.isPending
                ? "Pruning..."
                : `Prune >${retentionDays}d`}
            </Button>
          </div>
        </CardContent>
      </Card>

      {/* Invite */}
      <Card>
        <CardContent className="pt-4">
          <InviteEntry variant="settings-section" />
        </CardContent>
      </Card>

      {/* Exception Collector */}
      <ExceptionCollectorSection />

      {/* About */}
      <Card>
        <CardHeader>
          <CardTitle>
            {t("settings.about", "About")}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="flex items-center justify-between text-xs">
            <span className="text-muted-foreground">
              {t("settings.currentVersion", "Current Version")}
            </span>
            <span className="font-mono">v{displayAppVersion}</span>
          </div>
          {lastCheckTime && (
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">
                {t("settings.lastCheck", "Last Check")}
              </span>
              <span className="font-mono text-muted-foreground/60">
                {lastCheckTime}
              </span>
            </div>
          )}
          <Button
            variant="secondary"
            className="w-full"
            onClick={() => void handleCheckUpdate()}
            disabled={checkUpdateMutation.isPending}
          >
            {checkUpdateMutation.isPending
              ? t("settings.checking", "Checking...")
              : t("settings.checkUpdate", "Check for Updates")}
          </Button>
          {updateAvailable && (
            <div className="rounded-lg border border-blue-700 bg-blue-900/30 p-3 space-y-2">
              <p className="text-xs text-blue-300">
                v{updateVersion}{" "}
                {t("settings.available", "available")}
              </p>
              {updateNotes && (
                <pre className="text-xs text-muted-foreground whitespace-pre-wrap max-h-40 overflow-y-auto">
                  {updateNotes}
                </pre>
              )}
              <div className="flex gap-2">
                <Button
                  className="flex-1"
                  size="sm"
                  onClick={() => void handleInstallUpdate()}
                  disabled={installUpdateMutation.isPending}
                >
                  {installUpdateMutation.isPending
                    ? t("settings.installing", "Installing...")
                    : t("settings.updateNow", "Update Now")}
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  className="flex-1"
                  onClick={() => setUpdateAvailable(false)}
                >
                  {t("settings.later", "Later")}
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  className="flex-1"
                  onClick={() => void handleSkipUpdate(updateVersion)}
                >
                  {t("settings.skipVersion", "Skip")}
                </Button>
              </div>
            </div>
          )}
          {!updateAvailable && lastCheckTime && (
            <p className="text-xs text-green-400 text-center">
              {t("settings.upToDate", "You're up to date!")}
            </p>
          )}
        </CardContent>
      </Card>
    </div>
  );
}

// ── Exception Collector Section ────────────────────────────────────────

/** Exception collector — "共建计划" settings block. */
function ExceptionCollectorSection(): React.JSX.Element {
  // Queries
  const { data: ghInstalled } = useGhInstalled();
  const { data: projects = [] } = useProjectList();
  const { data: scanConfig } = useScanConfig();
  const queryClient = useQueryClient();

  // Mutations
  const triggerScanMutation = useTriggerExceptionScan();
  const setScanIntervalMutation = useSetScanInterval();
  const setEnabledMutation = useSetExceptionCollectorEnabled();
  const checkGhAuthMutation = useGhAuthenticated();

  // Local state
  const [scanIntervalMins, setScanIntervalMins] = useState(5);
  const [enabled, setEnabled] = useState(true);
  const [ghWarning, setGhWarning] = useState(false);
  const [scanMsg, setScanMsg] = useState("");

  // Sync from query
  useEffect(() => {
    if (scanConfig) {
      setScanIntervalMins(
        Math.round(scanConfig.scan_interval_secs / 60),
      );
      setEnabled(scanConfig.enabled);
    }
  }, [scanConfig]);

  const handleToggle = useCallback(
    async (checked: boolean): Promise<void> => {
      if (checked) {
        const authenticated =
          await checkGhAuthMutation.mutateAsync();
        if (!authenticated) {
          setGhWarning(true);
          return;
        }
        setGhWarning(false);
      }
      setEnabled(checked);
      setEnabledMutation.mutate(checked);
    },
    [checkGhAuthMutation, setEnabledMutation],
  );

  const handleScan = useCallback(async (): Promise<void> => {
    try {
      const msg = await triggerScanMutation.mutateAsync();
      setScanMsg(msg);
      toast.success(msg || "Scan complete");
    } catch (e: unknown) {
      toast.error(
        `Scan failed: ${e instanceof Error ? e.message : String(e)}`,
      );
    }
  }, [triggerScanMutation]);

  const handleScanIntervalChange = useCallback(
    (value: string): void => {
      const v = Math.max(1, Number(value));
      setScanIntervalMins(v);
      setScanIntervalMutation.mutate(v * 60);
    },
    [setScanIntervalMutation],
  );

  const handleRefreshGhStatus = useCallback((): void => {
    void queryClient.invalidateQueries({
      queryKey: queryKeys.exceptionCollector.ghInstalled,
    }).then(() => {
      // Also re-check auth to update the warning state
      return checkGhAuthMutation.mutateAsync();
    }).then((authed) => {
      if (authed) setGhWarning(false);
    }).catch(() => {
      // Silently handle refresh failure
    });
  }, [queryClient, checkGhAuthMutation]);

  const isScanning = triggerScanMutation.isPending;

  return (
    <Card>
      <CardContent className="space-y-4 pt-4">
        <div>
          <h3 className="text-sm font-semibold mb-1">共建计划</h3>
          <p className="text-xs text-muted-foreground mb-3">
            参与共建计划，自动收集异常并提交到 GitHub Issue
          </p>
        </div>

        {/* master toggle */}
        <div className="flex items-center justify-between rounded-md bg-muted/30 px-3 py-2">
          <span className="text-sm">
            {enabled ? "已启用" : "已暂停"}
          </span>
          <Switch
            checked={enabled}
            onCheckedChange={(checked) => {
              void handleToggle(checked);
            }}
          />
        </div>

        {ghWarning && (
          <p className="text-xs text-yellow-400 bg-yellow-400/10 rounded-md px-3 py-2">
            gh CLI 未登录。请先运行{" "}
            <code className="text-yellow-300 bg-muted px-1 rounded">
              gh auth login
            </code>{" "}
            登录后再启用共建计划。
          </p>
        )}

        {enabled && (
          <>
            {/* gh status */}
            <div className="flex items-center gap-3">
              <div
                className={`h-3 w-3 rounded-full ${
                  ghInstalled === undefined
                    ? "bg-muted-foreground"
                    : ghInstalled
                      ? "bg-green-400"
                      : "bg-yellow-400"
                }`}
              />
              <span className="text-sm">
                {ghInstalled === undefined
                  ? "检测中..."
                  : ghInstalled
                    ? "gh CLI 已安装 · 共建已激活"
                    : "gh CLI 未安装"}
              </span>
              <Button
                variant="secondary"
                size="xs"
                className="ml-auto"
                onClick={handleRefreshGhStatus}
              >
                重新检测
              </Button>
            </div>

            {ghInstalled === false && (
              <p className="text-xs text-yellow-400/80">
                安装 gh CLI 并登录后，异常将自动分析并创建 GitHub Issue。
              </p>
            )}

            {/* scan interval config */}
            <div className="flex items-center gap-3">
              <Label className="text-xs text-muted-foreground shrink-0">
                扫描间隔（分钟）
              </Label>
              <Input
                type="number"
                value={scanIntervalMins}
                min={1}
                max={1440}
                onChange={(e) =>
                  handleScanIntervalChange(e.target.value)
                }
                className="w-20"
              />
            </div>

            {/* project list */}
            {projects.length > 0 && (
              <div className="space-y-2">
                {projects.map((p: ProjectInfo) => (
                  <div
                    key={p.component}
                    className="flex items-center gap-3 rounded-md bg-muted/30 px-3 py-2"
                  >
                    <div className="flex-1 min-w-0">
                      <div className="text-sm truncate">
                        {p.component}
                      </div>
                      <a
                        href={`https://github.com/${p.github_repo}`}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="text-xs text-muted-foreground/60 hover:text-primary truncate block"
                      >
                        {p.github_repo}
                      </a>
                    </div>
                    <div className="flex items-center gap-3 text-xs shrink-0">
                      {p.total_collected > 0 ? (
                        <>
                          <span className="text-muted-foreground/60">
                            {p.total_collected} 总计
                          </span>
                          <span className="text-green-400/80">
                            {p.total_reported} 已上报
                          </span>
                          {p.pending > 0 && (
                            <span className="text-yellow-400">
                              {p.pending} 待上报
                            </span>
                          )}
                        </>
                      ) : (
                        <span className="text-muted-foreground/60">
                          暂无数据
                        </span>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* scan button */}
            <div className="flex items-center gap-3">
              <Button
                onClick={() => void handleScan()}
                disabled={isScanning}
              >
                {isScanning ? "扫描中..." : "手动扫描"}
              </Button>
              {scanMsg && (
                <span className="text-xs text-muted-foreground">
                  {scanMsg}
                </span>
              )}
            </div>
          </>
        )}
      </CardContent>
    </Card>
  );
}
