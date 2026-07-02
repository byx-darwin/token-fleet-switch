import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import i18n from "../i18n";
import { getSetting, setSetting, pruneCostRecords, testAiConnection, listModels, getProxyAuthToken, getProxyStatus, getCurrentAppVersion, checkAppUpdate, installAppUpdate, skipUpdateVersion, checkGhInstalled, checkGhAuthenticated, getProjectList, getScanConfig, setScanInterval, setExceptionCollectorEnabled, triggerExceptionScan } from "../invoke";
import type { ProjectInfo } from "../invoke";
import { Trash2, Wifi, Loader2 } from "lucide-react";
import InviteEntry from "../components/InviteEntry";

export default function SettingsPage(): React.JSX.Element {
  const { t } = useTranslation();
  // AI Config
  const [model, setModel] = useState("deepseek-v4-flash");
  const [maxTokens, setMaxTokens] = useState("100");
  const [autoSummary, setAutoSummary] = useState(false);
  const [summaryLang, setSummaryLang] = useState("zh");
  const [saved, setSaved] = useState(false);
  const [models, setModels] = useState<string[]>([]);
  // Test connection
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<string | null>(null);
  // Data Retention
  const [retentionDays, setRetentionDays] = useState(90);
  const [pruning, setPruning] = useState(false);
  const [pruneResult, setPruneResult] = useState<string | null>(null);
  // Theme
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  // Language
  const [language, setLanguage] = useState<"zh" | "en">("zh");
  // Exchange rate (CNY → USD)
  const [exchangeRate, setExchangeRate] = useState("7.25");
  // Proxy auth
  const [proxyToken, setProxyToken] = useState("(loading...)");
  // Proxy port (dynamic — respects TOKENFLEET_PROXY_PORT)
  const [proxyPort, setProxyPort] = useState<number>(11837);
  // App version & update
  const [appVersion, setAppVersion] = useState("...");
  const [updateAvailable, setUpdateAvailable] = useState(false);
  const [updateVersion, setUpdateVersion] = useState("");
  const [updateNotes, setUpdateNotes] = useState("");
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [lastCheckTime, setLastCheckTime] = useState<string | null>(null);

  useEffect(() => {
    void (async () => {
      const [mdl, tok, autoS, lang, ret, savedTheme, savedLang, savedRate] = await Promise.all([
        getSetting("ai.summary_model"),
        getSetting("ai.max_tokens"),
        getSetting("ai.auto_summary"),
        getSetting("ai.summary_lang"),
        getSetting("data.retention_days"),
        getSetting("app.theme"),
        getSetting("app.language"),
        getSetting("app.exchange_rate"),
      ]);
      if (mdl) setModel(mdl);
      if (tok) setMaxTokens(tok);
      if (autoS === "true") setAutoSummary(true);
      if (lang) setSummaryLang(lang);
      if (ret) setRetentionDays(Number(ret));
      if (savedTheme === "light" || savedTheme === "dark") setTheme(savedTheme);
      if (savedLang === "zh" || savedLang === "en") setLanguage(savedLang);
      if (savedRate) setExchangeRate(savedRate);
      // Sync with i18n
      const currentLang = i18n.language ?? "zh";
      setLanguage(currentLang as "zh" | "en");
      // Load available models
      listModels(undefined, true).then(ms => setModels(ms.map(m => (m as unknown as {clientName: string}).clientName).sort())).catch(() => {});
      getProxyAuthToken().then(setProxyToken).catch(() => {});
      getProxyStatus().then(s => { if (s.port) setProxyPort(s.port); }).catch(() => {});
      getCurrentAppVersion().then(setAppVersion).catch(() => {});
    })();
  }, []);

  const handleSaveAI = async (): Promise<void> => {
    await Promise.all([
      setSetting("ai.summary_model", model),
      setSetting("ai.max_tokens", maxTokens),
      setSetting("ai.auto_summary", autoSummary ? "true" : "false"),
      setSetting("ai.summary_lang", summaryLang),
      setSetting("data.retention_days", String(retentionDays)),
      setSetting("app.theme", theme),
      setSetting("app.language", language),
      setSetting("app.exchange_rate", exchangeRate),
    ]);
    setSaved(true);
    setTimeout(() => setSaved(false), 2000);
  };

  const handleTestConnection = async (): Promise<void> => {
    setTesting(true);
    setTestResult(null);
    try {
      const result = await testAiConnection(`http://127.0.0.1:${proxyPort}`, "token-fleet-switch-dev-key", model);
      setTestResult(result.success ? "✓ Connection successful" : `✗ HTTP ${result.status}`);
    } catch (e: unknown) {
      setTestResult(`✗ ${e instanceof Error ? e.message : String(e)}`);
    }
    setTesting(false);
  };

  const handlePrune = async (): Promise<void> => {
    setPruning(true);
    setPruneResult(null);
    try {
      const deleted = await pruneCostRecords(retentionDays);
      setPruneResult(`Deleted ${deleted} records older than ${retentionDays} days`);
    } catch (e: unknown) {
      setPruneResult(`Failed: ${e instanceof Error ? e.message : String(e)}`);
    }
    setPruning(false);
  };

  const handleThemeChange = (t: "dark" | "light"): void => {
    setTheme(t);
    if (t === "light") {
      document.documentElement.classList.add("light");
    } else {
      document.documentElement.classList.remove("light");
    }
  };

  const handleLanguageChange = (lang: "zh" | "en"): void => {
    setLanguage(lang);
    void i18n.changeLanguage(lang);
  };

  const modelOptions = models.length > 0 ? models : [model];

  return (
    <div className="space-y-6">
      {/* AI Configuration */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-4">
        <h2 className="text-sm font-semibold text-slate-200">{t("settings.aiConfig")}</h2>
        {/* Proxy connection info — same format as Agent proxy mode */}
        <div className="rounded-lg border border-slate-700 bg-slate-800/50 p-3 space-y-2">
          <div className="flex items-center justify-between text-xs">
            <span className="text-slate-400">{t("agents.currentPort")}</span>
            <span className="font-mono text-slate-300">{proxyPort}</span>
          </div>
          <div className="flex items-center justify-between text-xs">
            <span className="text-slate-400">{t("agents.currentToken")}</span>
            <span className="font-mono text-slate-500">{proxyToken}</span>
          </div>
        </div>
        <div className="space-y-3">
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="text-xs text-slate-400 block mb-1">{t("settings.defaultModel")}</label>
              <select value={model} onChange={(e) => setModel(e.target.value)}
                className="w-full rounded-md border border-slate-700 bg-slate-800 px-3 py-2 text-sm text-slate-200 focus:border-brand-500 focus:outline-none">
                {modelOptions.map(m => <option key={m} value={m}>{m}</option>)}
              </select>
            </div>
            <div>
              <label className="text-xs text-slate-400 block mb-1">{t("settings.maxTokens")}</label>
              <input type="number" value={maxTokens} onChange={(e) => setMaxTokens(e.target.value)}
                className="w-full rounded-md border border-slate-700 bg-slate-800 px-3 py-2 text-sm text-slate-200 focus:border-brand-500 focus:outline-none" />
            </div>
          </div>
        </div>
        <div className="flex items-center gap-3">
          <label className="flex items-center gap-2 text-xs text-slate-400 cursor-pointer">
            <input type="checkbox" checked={autoSummary} onChange={(e) => setAutoSummary(e.target.checked)}
              className="rounded border-slate-700 bg-slate-800 text-brand-500 focus:ring-brand-500" />
            {t("settings.autoSummary")}
          </label>
          <button onClick={handleTestConnection} disabled={testing}
            className="flex items-center gap-1 rounded-md border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs text-slate-400 hover:text-slate-200 transition-colors disabled:opacity-50">
            {testing ? <Loader2 className="h-3 w-3 animate-spin" /> : <Wifi className="h-3 w-3" />}
            Test
          </button>
          {testResult && (
            <span className={`text-xs ${testResult.startsWith("✓") ? "text-emerald-400" : "text-red-400"}`}>
              {testResult}
            </span>
          )}
        </div>
        <div>
          <label className="text-xs text-slate-400 block mb-1">{t("settings.summaryLang")}</label>
          <select value={summaryLang} onChange={(e) => setSummaryLang(e.target.value)}
            className="w-32 rounded-md border border-slate-700 bg-slate-800 px-3 py-1.5 text-sm text-slate-200 focus:border-brand-500 focus:outline-none">
            <option value="zh">中文</option>
            <option value="en">English</option>
          </select>
        </div>
        <button onClick={handleSaveAI}
          className="rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700 transition-colors">
          {saved ? t("settings.saved") : t("settings.save")}
        </button>
      </div>

      {/* Appearance */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-4">
        <h2 className="text-sm font-semibold text-slate-200">{t("settings.appearance", "Appearance")}</h2>
        {/* Theme */}
        <div>
          <label className="text-xs text-slate-400 block mb-2">{t("settings.theme", "Theme")}</label>
          <div className="flex gap-2">
            {(["dark", "light"] as const).map(t => (
              <button key={t} onClick={() => handleThemeChange(t)}
                className={`rounded-lg border px-4 py-2 text-xs font-medium transition-colors ${
                  theme === t
                    ? "border-brand-500 bg-brand-500/10 text-brand-400"
                    : "border-slate-700 bg-slate-800 text-slate-400 hover:border-slate-600"
                }`}>
                {t === "dark" ? "🌙 Dark" : "☀️ Light"}
              </button>
            ))}
          </div>
        </div>
        {/* Language */}
        <div>
          <label className="text-xs text-slate-400 block mb-2">{t("settings.language", "Language")}</label>
          <div className="flex gap-2">
            {(["zh", "en"] as const).map(l => (
              <button key={l} onClick={() => handleLanguageChange(l)}
                className={`rounded-lg border px-4 py-2 text-xs font-medium transition-colors ${
                  language === l
                    ? "border-brand-500 bg-brand-500/10 text-brand-400"
                    : "border-slate-700 bg-slate-800 text-slate-400 hover:border-slate-600"
                }`}>
                {l === "zh" ? "🇨🇳 中文" : "🇺🇸 English"}
              </button>
            ))}
          </div>
        </div>
        {/* Currency */}
        <div>
          <label className="text-xs text-slate-400 block mb-2">{t("settings.currency", "Currency")}</label>
          {language === "zh" ? (
            <div className="flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-800/50 px-3 py-2">
              <span className="text-xs text-slate-300">{t("settings.cnyLabel", "人民币 ¥ (CNY)")}</span>
            </div>
          ) : (
            <div className="space-y-2">
              <div className="flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-800/50 px-3 py-2">
                <span className="text-xs text-slate-300">{t("settings.usdLabel", "Dollar $ (USD)")}</span>
              </div>
              <div>
                <label className="text-xs text-slate-500 block mb-1">
                  {t("settings.exchangeRate", "Exchange Rate")} (CNY → USD)
                </label>
                <div className="flex items-center gap-2">
                  <input
                    type="number"
                    value={exchangeRate}
                    onChange={(e) => setExchangeRate(e.target.value)}
                    step="0.01"
                    min="1"
                    max="20"
                    className="w-24 rounded-md border border-slate-700 bg-slate-800 px-2 py-1 text-xs text-slate-200 focus:border-brand-500 focus:outline-none"
                  />
                  <span className="text-xs text-slate-500">¥1 = ${(1 / Number(exchangeRate || 7.25)).toFixed(4)}</span>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Data Retention */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-4">
        <h2 className="text-sm font-semibold text-slate-200">{t("settings.dataRetention")}</h2>
        <div className="flex items-end gap-4">
          <div>
            <label className="text-xs text-slate-400 block mb-1">{t("settings.keepDays")}</label>
            <input type="number" value={retentionDays} onChange={(e) => setRetentionDays(Number(e.target.value))}
              min={1} max={365}
              className="w-24 rounded-md border border-slate-700 bg-slate-800 px-3 py-2 text-sm text-slate-200 focus:border-brand-500 focus:outline-none" />
            <span className="ml-2 text-xs text-slate-500">days</span>
          </div>
          <button
            onClick={handlePrune}
            disabled={pruning}
            className="flex items-center gap-1.5 rounded-lg border border-red-800 bg-red-900/20 px-4 py-2 text-xs font-medium text-red-400 hover:bg-red-900/30 transition-colors disabled:opacity-50"
          >
            <Trash2 className="h-3.5 w-3.5" />
            {pruning ? "Pruning..." : `Prune >${retentionDays}d`}
          </button>
        </div>
        {pruneResult && (
          <div className="rounded-lg border border-slate-700 bg-slate-800/50 px-3 py-2 text-xs text-slate-400">
            {pruneResult}
          </div>
        )}
      </div>

      {/* Invite */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6">
        <InviteEntry variant="settings-section" />
      </div>

        {/* ── Exception Collector / 共建计划 ── */}
        <ExceptionCollectorSection />

        {/* ── About ─────────────────────────────────────── */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-4">
        <h2 className="text-sm font-semibold text-slate-200">{t("settings.about", "About")}</h2>
        <div className="space-y-3">
          <div className="flex items-center justify-between text-xs">
            <span className="text-slate-400">{t("settings.currentVersion", "Current Version")}</span>
            <span className="font-mono text-slate-300">v{appVersion}</span>
          </div>
          {lastCheckTime && (
            <div className="flex items-center justify-between text-xs">
              <span className="text-slate-400">{t("settings.lastCheck", "Last Check")}</span>
              <span className="font-mono text-slate-500">{lastCheckTime}</span>
            </div>
          )}
          <button
            onClick={async () => {
              setCheckingUpdate(true);
              try {
                const result = await checkAppUpdate();
                setLastCheckTime(new Date().toLocaleString());
                if (result.available) {
                  setUpdateAvailable(true);
                  setUpdateVersion(result.latestVersion);
                  setUpdateNotes(result.releaseNotes ?? "");
                } else {
                  setUpdateAvailable(false);
                }
              } catch {
                // Silently handle check failure
              }
              setCheckingUpdate(false);
            }}
            disabled={checkingUpdate}
            className="w-full rounded-md bg-slate-700 px-4 py-2 text-xs font-medium text-slate-200 hover:bg-slate-600 disabled:opacity-50"
          >
            {checkingUpdate ? t("settings.checking", "Checking...") : t("settings.checkUpdate", "Check for Updates")}
          </button>
          {updateAvailable && (
            <div className="rounded-lg border border-blue-700 bg-blue-900/30 p-3 space-y-2">
              <p className="text-xs text-blue-300">
                v{updateVersion} {t("settings.available", "available")}
              </p>
              {updateNotes && (
                <pre className="text-xs text-slate-400 whitespace-pre-wrap max-h-40 overflow-y-auto">{updateNotes}</pre>
              )}
              <div className="flex gap-2">
                <button
                  onClick={async () => {
                    setInstalling(true);
                    try {
                      await installAppUpdate();
                    } catch {
                      // Handle install failure
                    }
                    setInstalling(false);
                  }}
                  disabled={installing}
                  className="flex-1 rounded-md bg-brand-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-brand-600 disabled:opacity-50"
                >
                  {installing ? t("settings.installing", "Installing...") : t("settings.updateNow", "Update Now")}
                </button>
                <button
                  onClick={() => setUpdateAvailable(false)}
                  className="flex-1 rounded-md bg-slate-700 px-3 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-600"
                >
                  {t("settings.later", "Later")}
                </button>
                <button
                  onClick={async () => {
                    await skipUpdateVersion(updateVersion);
                    setUpdateAvailable(false);
                  }}
                  className="flex-1 rounded-md bg-slate-700 px-3 py-1.5 text-xs font-medium text-slate-400 hover:bg-slate-600"
                >
                  {t("settings.skipVersion", "Skip")}
                </button>
              </div>
            </div>
          )}
          {!updateAvailable && lastCheckTime && (
            <p className="text-xs text-green-400 text-center">{t("settings.upToDate", "You're up to date!")}</p>
          )}
        </div>
      </div>
    </div>
  );
}

/** Exception collector — "共建计划" settings block. */
function ExceptionCollectorSection(): React.JSX.Element {
  const [ghInstalled, setGhInstalled] = useState<boolean | null>(null);
  const [scanning, setScanning] = useState(false);
  const [projects, setProjects] = useState<ProjectInfo[]>([]);
  const [scanMsg, setScanMsg] = useState("");
  const [scanIntervalMins, setScanIntervalMins] = useState(5);
  const [enabled, setEnabled] = useState(true);
  const [ghWarning, setGhWarning] = useState(false);

  useEffect(() => {
    void checkGhInstalled().then(setGhInstalled);
    void getProjectList().then(setProjects);
    void getScanConfig().then((cfg) => {
      setScanIntervalMins(Math.round(cfg.scan_interval_secs / 60));
      setEnabled(cfg.enabled);
    });
  }, []);

  const handleScan = async (): Promise<void> => {
    setScanning(true);
    try {
      const msg = await triggerExceptionScan();
      setScanMsg(msg);
      // Refresh project list after scan
      void getProjectList().then(setProjects);
    } finally {
      setScanning(false);
    }
  };

  return (
    <div className="rounded-xl border border-slate-700/50 bg-slate-900/70 backdrop-blur-sm p-6">
      <h3 className="text-sm font-semibold text-white mb-1">共建计划</h3>
      <p className="text-xs text-slate-400 mb-3">
        参与共建计划，自动收集异常并提交到 GitHub Issue
      </p>

      {/* master toggle */}
      <div className="flex items-center justify-between mb-4 rounded-md bg-slate-800/50 px-3 py-2">
        <span className="text-sm text-slate-300">
          {enabled ? "已启用" : "已暂停"}
        </span>
        <button
          onClick={async () => {
            if (!enabled) {
              // Turning ON: check gh auth first
              const authenticated = await checkGhAuthenticated();
              if (!authenticated) {
                setGhWarning(true);
                return;
              }
              setGhWarning(false);
            }
            setEnabled(!enabled);
            void setExceptionCollectorEnabled(!enabled);
          }}
          className={`relative h-6 w-10 rounded-full transition-colors duration-200 ${
            enabled ? "bg-brand-500" : "bg-slate-500"
          }`}
        >
          <span
            className={`absolute top-0.5 left-0.5 h-5 w-5 rounded-full bg-white shadow transition-transform duration-200 ${
              enabled ? "translate-x-4" : "translate-x-0"
            }`}
          />
        </button>
      </div>

      {ghWarning && (
        <p className="text-xs text-yellow-400 mb-3 bg-yellow-400/10 rounded-md px-3 py-2">
          gh CLI 未登录。请先运行 <code className="text-yellow-300 bg-slate-700 px-1 rounded">gh auth login</code> 登录后再启用共建计划。
        </p>
      )}

      {enabled && (
        <>
          {/* gh status */}
      <div className="flex items-center gap-3 mb-4">
        <div
          className={`h-3 w-3 rounded-full ${
            ghInstalled === null ? "bg-slate-500" : ghInstalled ? "bg-green-400" : "bg-yellow-400"
          }`}
        />
        <span className="text-sm text-slate-300">
          {ghInstalled === null
            ? "检测中..."
            : ghInstalled
              ? "gh CLI 已安装 · 共建已激活"
              : "gh CLI 未安装"}
        </span>
        <button
          onClick={() => void checkGhInstalled().then(setGhInstalled)}
          className="ml-auto rounded-md bg-slate-700 px-3 py-1 text-xs text-slate-300 hover:bg-slate-600"
        >
          重新检测
        </button>
      </div>

      {!ghInstalled && ghInstalled !== null && (
        <p className="text-xs text-yellow-400/80 mb-4">
          安装 gh CLI 并登录后，异常将自动分析并创建 GitHub Issue。
        </p>
      )}

      {/* scan interval config */}
      <div className="flex items-center gap-3 mb-4">
        <label className="text-xs text-slate-400 shrink-0">扫描间隔（分钟）</label>
        <input
          type="number"
          value={scanIntervalMins}
          min={1}
          max={1440}
          onChange={(e) => {
            const v = Math.max(1, Number(e.target.value));
            setScanIntervalMins(v);
            void setScanInterval(v * 60);
          }}
          className="w-20 rounded-md bg-slate-800 border border-slate-600 px-2 py-1 text-sm text-white"
        />
      </div>

      {/* project list */}
      {projects.length > 0 && (
        <div className="space-y-2 mb-4">
          {projects.map((p) => (
            <div
              key={p.component}
              className="flex items-center gap-3 rounded-md bg-slate-800/50 px-3 py-2"
            >
              <div className="flex-1 min-w-0">
                <div className="text-sm text-slate-200 truncate">{p.component}</div>
                <a
                  href={`https://github.com/${p.github_repo}`}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="text-xs text-slate-500 hover:text-brand-400 truncate block"
                >
                  {p.github_repo}
                </a>
              </div>
              <div className="flex items-center gap-3 text-xs shrink-0">
                {p.total_collected > 0 ? (
                  <>
                    <span className="text-slate-500">{p.total_collected} 总计</span>
                    <span className="text-green-400/80">{p.total_reported} 已上报</span>
                    {p.pending > 0 && (
                      <span className="text-yellow-400">{p.pending} 待上报</span>
                    )}
                  </>
                ) : (
                  <span className="text-slate-500">暂无数据</span>
                )}
              </div>
            </div>
          ))}
        </div>
      )}

      {/* scan button */}
      <div className="flex items-center gap-3">
        <button
          onClick={handleScan}
          disabled={scanning}
          className="rounded-md bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-500 disabled:opacity-50"
        >
          {scanning ? "扫描中..." : "手动扫描"}
        </button>
        {scanMsg && (
          <span className="text-xs text-slate-400">{scanMsg}</span>
        )}
      </div>
        </>
      )}
    </div>
  );
}
