import { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { checkToolVersion, upgradeTool, type ToolVersionStatus } from "../invoke";
import { CheckCircle, ArrowUpCircle, AlertCircle } from "lucide-react";
import { Button } from "./ui/button";
import { Card } from "./ui/card";

interface ToolVersionCardProps {
  tool: string;
}

export default function ToolVersionCard({ tool }: ToolVersionCardProps): React.JSX.Element {
  const { t } = useTranslation();
  const [status, setStatus] = useState<ToolVersionStatus | null>(null);
  const [upgrading, setUpgrading] = useState(false);
  const [upgradeResult, setUpgradeResult] = useState<string | null>(null);

  useEffect(() => {
    checkToolVersion(tool).then(setStatus).catch(() => {});
  }, [tool]);

  const handleUpgrade = async (): Promise<void> => {
    setUpgrading(true);
    setUpgradeResult(null);
    try {
      const result = await upgradeTool(tool);
      setUpgradeResult(result);
      // Refresh status
      const newStatus = await checkToolVersion(tool);
      setStatus(newStatus);
    } catch (e: unknown) {
      setUpgradeResult(`Failed: ${e instanceof Error ? e.message : String(e)}`);
    }
    setUpgrading(false);
  };

  return (
    <Card className="p-4 space-y-2">
      <div className="flex items-center justify-between">
        <h4 className="text-sm font-semibold text-foreground">{tool}</h4>
        {status && <StatusIcon status={status} />}
      </div>

      {!status && (
        <p className="text-xs text-muted-foreground">{t("common.loading", "Loading...")}</p>
      )}

      {status && !status.installed && (
        <div className="space-y-2">
          <p className="text-xs text-amber-400">
            <AlertCircle className="inline w-3 h-3 mr-1" />
            {t("tools.notInstalled", "Not installed")}
          </p>
          <Button
            onClick={handleUpgrade}
            disabled={upgrading}
            variant="default"
            size="sm"
            className="w-full"
          >
            {upgrading ? t("tools.installing", "Installing...") : t("tools.install", "Install")}
          </Button>
        </div>
      )}

      {status && status.installed && status.needsUpgrade && (
        <div className="space-y-2">
          <div className="grid grid-cols-2 gap-2 text-xs text-muted-foreground">
            <span>{t("tools.installed", "Installed")}: <code className="text-foreground">v{status.currentVersion}</code></span>
            <span>{t("tools.latest", "Latest")}: <code className="text-green-400">v{status.latestVersion}</code></span>
          </div>
          <Button
            onClick={handleUpgrade}
            disabled={upgrading}
            variant="default"
            size="sm"
            className="w-full"
          >
            {upgrading
              ? t("tools.upgrading", "Upgrading...")
              : `${t("tools.upgradeTo", "Upgrade to")} v${status.latestVersion}`}
          </Button>
        </div>
      )}

      {status && status.installed && !status.needsUpgrade && (
        <p className="text-xs text-green-400">
          <CheckCircle className="inline w-3 h-3 mr-1" />
          {t("tools.upToDate", "Up to date")} (v{status.currentVersion})
        </p>
      )}

      {upgradeResult && (
        <p className={`text-xs ${upgradeResult.startsWith("Failed") ? "text-destructive" : "text-green-400"}`}>
          {upgradeResult}
        </p>
      )}
    </Card>
  );
}

function StatusIcon({ status }: { status: ToolVersionStatus }): React.JSX.Element {
  if (!status.installed) {
    return <AlertCircle className="w-4 h-4 text-amber-400" />;
  }
  if (status.needsUpgrade) {
    return <ArrowUpCircle className="w-4 h-4 text-blue-400" />;
  }
  return <CheckCircle className="w-4 h-4 text-green-400" />;
}
