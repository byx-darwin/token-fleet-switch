import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getSetting, setSetting } from "../invoke";

export default function SettingsPage(): React.JSX.Element {
  const { t } = useTranslation();
  const [baseUrl, setBaseUrl] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [model, setModel] = useState("deepseek-chat");
  const [maxTokens, setMaxTokens] = useState("100");
  const [autoSummary, setAutoSummary] = useState(false);
  const [summaryLang, setSummaryLang] = useState("zh");
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    void (async () => {
      const url = await getSetting("ai.base_url");
      const key = await getSetting("ai.api_key");
      const mdl = await getSetting("ai.summary_model");
      const tok = await getSetting("ai.max_tokens");
      const autoS = await getSetting("ai.auto_summary");
      const lang = await getSetting("ai.summary_lang");
      if (url) setBaseUrl(url);
      if (autoS === "true") setAutoSummary(true);
      if (lang) setSummaryLang(lang);
      if (key) setApiKey(key);
      if (mdl) setModel(mdl);
      if (tok) setMaxTokens(tok);
    })();
  }, []);

  const handleSave = async (): Promise<void> => {
    await setSetting("ai.base_url", baseUrl);
    await setSetting("ai.api_key", apiKey);
    await setSetting("ai.summary_model", model);
    await setSetting("ai.max_tokens", maxTokens);
    await setSetting("ai.auto_summary", autoSummary ? "true" : "false");
    await setSetting("ai.summary_lang", summaryLang);
    setSaved(true);
    setTimeout(() => setSaved(false), 2000);
  };

  return (
    <div className="space-y-6">
      <div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-4">
        <h2 className="text-sm font-semibold text-slate-200">{t("settings.aiConfig")}</h2>

        <div className="space-y-3">
          <div>
            <label className="text-xs text-slate-400 block mb-1">{t("settings.baseUrl")}</label>
            <input value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)}
              className="w-full rounded-md border border-slate-700 bg-slate-800 px-3 py-2 text-sm text-slate-200 font-mono focus:border-brand-500 focus:outline-none" />
          </div>
          <div>
            <label className="text-xs text-slate-400 block mb-1">{t("settings.apiKey")}</label>
            <input type="password" value={apiKey} onChange={(e) => setApiKey(e.target.value)}
              className="w-full rounded-md border border-slate-700 bg-slate-800 px-3 py-2 text-sm text-slate-200 font-mono focus:border-brand-500 focus:outline-none" />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="text-xs text-slate-400 block mb-1">{t("settings.defaultModel")}</label>
              <select value={model} onChange={(e) => setModel(e.target.value)}
                className="w-full rounded-md border border-slate-700 bg-slate-800 px-3 py-2 text-sm text-slate-200 focus:border-brand-500 focus:outline-none">
                <option value="deepseek-chat">deepseek-chat</option>
                <option value="deepseek-v4-flash">deepseek-v4-flash</option>
                <option value="claude-haiku-4-5">claude-haiku-4-5</option>
              </select>
            </div>
            <div>
              <label className="text-xs text-slate-400 block mb-1">{t("settings.maxTokens")}</label>
              <input type="number" value={maxTokens} onChange={(e) => setMaxTokens(e.target.value)}
                className="w-full rounded-md border border-slate-700 bg-slate-800 px-3 py-2 text-sm text-slate-200 focus:border-brand-500 focus:outline-none" />
            </div>
          </div>
        </div>

        <label className="flex items-center gap-2 text-xs text-slate-400 cursor-pointer">
          <input type="checkbox" checked={autoSummary} onChange={(e) => setAutoSummary(e.target.checked)}
            className="rounded border-slate-700 bg-slate-800 text-brand-500 focus:ring-brand-500" />
          {t("settings.autoSummary")}
        </label>

        <div>
          <label className="text-xs text-slate-400 block mb-1">{t("settings.summaryLang")}</label>
          <select value={summaryLang} onChange={(e) => setSummaryLang(e.target.value)}
            className="w-32 rounded-md border border-slate-700 bg-slate-800 px-3 py-1.5 text-sm text-slate-200 focus:border-brand-500 focus:outline-none">
            <option value="zh">中文</option>
            <option value="en">English</option>
          </select>
        </div>

        <button onClick={handleSave}
          className="rounded-lg bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700 transition-colors">
          {saved ? t("settings.saved") : t("settings.save")}
        </button>
      </div>
    </div>
  );
}
