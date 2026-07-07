import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "./ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";

interface UpdateDialogProps {
  currentVersion: string;
  latestVersion: string;
  releaseNotes: string;
  onInstall: () => Promise<void>;
  onSkip: () => void;
  onClose: () => void;
}

export default function UpdateDialog({
  currentVersion,
  latestVersion,
  releaseNotes,
  onInstall,
  onSkip,
  onClose,
}: UpdateDialogProps): React.JSX.Element {
  const { t } = useTranslation();
  const [installing, setInstalling] = useState(false);

  const handleInstall = async (): Promise<void> => {
    setInstalling(true);
    try {
      await onInstall();
    } catch {
      setInstalling(false);
    }
  };

  return (
    <Dialog open onOpenChange={(open) => { if (!open) onClose(); }}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {t("update.newVersionAvailable", "New Version Available")}
          </DialogTitle>
          <DialogDescription className="flex items-center gap-1">
            <span className="font-mono text-muted-foreground">v{currentVersion}</span>
            <span className="text-muted-foreground/50 mx-1">→</span>
            <span className="font-mono text-green-400 font-semibold">v{latestVersion}</span>
          </DialogDescription>
        </DialogHeader>

        {/* Changelog */}
        {releaseNotes && (
          <div className="rounded-lg border border-border bg-muted/50 p-3">
            <h3 className="text-xs font-semibold text-muted-foreground mb-2">
              {t("update.changelog", "Changelog")}
            </h3>
            <pre className="text-xs whitespace-pre-wrap max-h-48 overflow-y-auto">
              {releaseNotes}
            </pre>
          </div>
        )}

        {/* Actions */}
        <div className="flex gap-3">
          <Button
            onClick={handleInstall}
            disabled={installing}
            className="flex-1"
          >
            {installing ? t("update.installing", "Installing...") : t("update.updateNow", "Update Now")}
          </Button>
          <Button
            variant="secondary"
            onClick={onSkip}
            className="flex-1"
          >
            {t("update.skipVersion", "Skip This Version")}
          </Button>
          <Button
            variant="outline"
            onClick={onClose}
          >
            {t("update.remindLater", "Remind Later")}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
