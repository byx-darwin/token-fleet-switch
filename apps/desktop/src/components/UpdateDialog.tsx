import { useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";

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
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60">
      <div className="w-full max-w-lg rounded-xl border border-slate-700 bg-slate-900 p-6 shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between mb-4">
          <h2 className="text-lg font-semibold text-slate-100">
            {t("update.newVersionAvailable", "New Version Available")}
          </h2>
          <button onClick={onClose} className="text-slate-500 hover:text-slate-300">
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Version info */}
        <div className="flex items-center gap-3 mb-4 text-sm">
          <span className="font-mono text-slate-400">v{currentVersion}</span>
          <span className="text-slate-600">→</span>
          <span className="font-mono text-green-400 font-semibold">v{latestVersion}</span>
        </div>

        {/* Changelog */}
        {releaseNotes && (
          <div className="mb-4 rounded-lg border border-slate-700 bg-slate-800/50 p-3">
            <h3 className="text-xs font-semibold text-slate-400 mb-2">
              {t("update.changelog", "Changelog")}
            </h3>
            <pre className="text-xs text-slate-300 whitespace-pre-wrap max-h-48 overflow-y-auto">
              {releaseNotes}
            </pre>
          </div>
        )}

        {/* Actions */}
        <div className="flex gap-3">
          <button
            onClick={handleInstall}
            disabled={installing}
            className="flex-1 rounded-md bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-600 disabled:opacity-50"
          >
            {installing ? t("update.installing", "Installing...") : t("update.updateNow", "Update Now")}
          </button>
          <button
            onClick={onSkip}
            className="flex-1 rounded-md bg-slate-700 px-4 py-2 text-sm font-medium text-slate-300 hover:bg-slate-600"
          >
            {t("update.skipVersion", "Skip This Version")}
          </button>
          <button
            onClick={onClose}
            className="rounded-md bg-slate-700 px-4 py-2 text-sm font-medium text-slate-400 hover:bg-slate-600"
          >
            {t("update.remindLater", "Remind Later")}
          </button>
        </div>
      </div>
    </div>
  );
}
