import { useTranslation } from "react-i18next";
import { Button } from "./ui/button";
import { Badge } from "./ui/badge";

export function Header(): React.JSX.Element {
  const { t, i18n } = useTranslation();

  const toggleLang = (): void => {
    const next = i18n.language === "en" ? "zh" : "en";
    void i18n.changeLanguage(next);
  };

  return (
    <header className="flex h-14 items-center border-b border-border bg-card/50 px-6">
      <span className="text-sm text-foreground">{t("app.subtitle")}</span>

      <div className="ml-auto flex items-center gap-3">
        {/* Language toggle */}
        <Button onClick={toggleLang} variant="outline" size="sm">
          {i18n.language === "en" ? "中文" : "English"}
        </Button>

        {/* Health indicator */}
        <Badge variant="outline" className="gap-1.5 px-3 py-1">
          <span className="inline-block h-2 w-2 rounded-full bg-emerald-500" />
          {t("app.healthy")}
        </Badge>
      </div>
    </header>
  );
}
