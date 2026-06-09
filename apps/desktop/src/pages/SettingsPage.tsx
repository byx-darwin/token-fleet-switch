import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import i18n from "../i18n";
import { getSetting, setSetting, pruneCostRecords, getDbInfo, testAiConnection, listModels, getProxyAuthToken } from "../invoke";
import { Trash2, Info, Wifi, Loader2 } from "lucide-react";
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
  // About
  const [dbInfo, setDbInfo] = useState<{ dbPath: string; proxyDbPath: string } | null>(null);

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
      // Load available models + DB info
      listModels(undefined, true).then(ms => setModels(ms.map(m => (m as unknown as {clientName: string}).clientName).sort())).catch(() => {});
      getDbInfo().then(setDbInfo).catch(() => {});
      getProxyAuthToken().then(setProxyToken).catch(() => {});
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
      const result = await testAiConnection("http://127.0.0.1:11837", "token-fleet-switch-dev-key", model);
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
    i18n.changeLanguage(lang);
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
            <span className="font-mono text-slate-300">11837</span>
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

      {/* About */}
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-3">
        <h2 className="text-sm font-semibold text-slate-200 flex items-center gap-1.5">
          <Info className="h-4 w-4" />
          {t("settings.about")}
        </h2>
        <div className="text-xs text-slate-400 space-y-1">
          <p>TokenFleet Switch <span className="text-slate-500">v0.1.0</span></p>
          <p>Proxy: <span className="text-slate-500">agent-proxy-rust</span></p>
          {dbInfo && (
            <>
              <p className="text-slate-600 mt-2">DB Paths:</p>
              <p className="font-mono text-[11px] text-slate-600 break-all">{dbInfo.dbPath}</p>
              <p className="font-mono text-[11px] text-slate-600 break-all">{dbInfo.proxyDbPath}</p>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
