import { useTranslation } from "react-i18next";

export function Header(): React.JSX.Element {
  const { t, i18n } = useTranslation();

  const toggleLang = (): void => {
    const next = i18n.language === "en" ? "zh" : "en";
    void i18n.changeLanguage(next);
  };

  return (
    <header className="flex h-14 items-center border-b border-slate-800 bg-slate-900/50 px-6">
      <span className="text-sm text-slate-300">{t("app.subtitle")}</span>

      <div className="ml-auto flex items-center gap-3">
        {/* Language toggle */}
        <button
          onClick={toggleLang}
          className="rounded-md border border-slate-700 bg-slate-800/60 px-2.5 py-1 text-xs text-slate-400 transition-colors hover:bg-slate-700/60 hover:text-slate-300"
        >
          {i18n.language === "en" ? "中文" : "English"}
        </button>

        {/* Health indicator */}
        <div className="flex items-center gap-1.5 rounded-full bg-slate-800/60 px-3 py-1">
          <span className="inline-block h-2 w-2 rounded-full bg-emerald-500" />
          <span className="text-xs text-slate-400">{t("app.healthy")}</span>
        </div>
      </div>
    </header>
  );
}
