import { X } from "lucide-react";
import { useTranslation } from "react-i18next";

interface UpdateBannerProps {
  version: string;
  onViewDetails: () => void;
  onDismiss: () => void;
}

export default function UpdateBanner({ version, onViewDetails, onDismiss }: UpdateBannerProps): React.JSX.Element {
  const { t } = useTranslation();

  return (
    <div className="flex items-center justify-between bg-blue-600/90 px-4 py-2 text-xs text-white">
      <span>
        {t("update.newVersion", "New version")} <strong>v{version}</strong> {t("update.available", "available")}
      </span>
      <div className="flex items-center gap-3">
        <button
          onClick={onViewDetails}
          className="underline hover:no-underline font-medium"
        >
          {t("update.viewDetails", "View Details")}
        </button>
        <button
          onClick={onDismiss}
          className="text-white/70 hover:text-white"
        >
          {t("update.later", "Later")}
        </button>
        <button
          onClick={onDismiss}
          className="text-white/50 hover:text-white"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
}
