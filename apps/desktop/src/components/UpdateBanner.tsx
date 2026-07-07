import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "./ui/button";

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
      <div className="flex items-center gap-1">
        <Button
          variant="link"
          size="sm"
          onClick={onViewDetails}
          className="text-white underline hover:no-underline h-auto py-0"
        >
          {t("update.viewDetails", "View Details")}
        </Button>
        <Button
          variant="link"
          size="sm"
          onClick={onDismiss}
          className="text-white/70 hover:text-white h-auto py-0"
        >
          {t("update.later", "Later")}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          onClick={onDismiss}
          className="text-white/50 hover:text-white hover:bg-transparent h-6 w-6"
        >
          <X className="w-3.5 h-3.5" />
        </Button>
      </div>
    </div>
  );
}
