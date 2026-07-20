import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

/** A single protocol's configuration. */
export interface ProtocolConfig {
  protocol: string;
  rewritePath: string;
}

/** Props for the ProtocolConfigEditor component. */
export interface ProtocolConfigEditorProps {
  /** Current protocol configurations. */
  value: ProtocolConfig[];
  /** Called when protocols change (toggle or rewritePath edit). */
  onChange: (configs: ProtocolConfig[]) => void;
  /** Available protocol options to show as checkboxes. */
  protocols: Array<{ value: string; label: string }>;
  /** When true, show rewritePath inputs below checked protocols. */
  showRewritePath?: boolean;
}

/** Default placeholder paths per protocol. */
const PLACEHOLDER_PATHS: Record<string, string> = {
  anthropic_messages: "/v1/messages",
  openai_chat: "/v1/chat/completions",
  openai_responses: "/openai/v1/responses",
};

/**
 * Protocol configuration editor — renders checkboxes for protocol selection
 * with optional per-protocol rewritePath inputs.
 */
export default function ProtocolConfigEditor({
  value,
  onChange,
  protocols,
  showRewritePath = false,
}: ProtocolConfigEditorProps) {
  const { t } = useTranslation();

  const handleToggle = (protocolValue: string, checked: boolean) => {
    if (checked) {
      onChange([...value, { protocol: protocolValue, rewritePath: "" }]);
    } else {
      onChange(value.filter((c) => c.protocol !== protocolValue));
    }
  };

  const handleRewritePathChange = (protocolValue: string, newPath: string) => {
    onChange(
      value.map((c) =>
        c.protocol === protocolValue ? { ...c, rewritePath: newPath } : c,
      ),
    );
  };

  const isChecked = (protocolValue: string) =>
    value.some((c) => c.protocol === protocolValue);

  const getRewritePath = (protocolValue: string) =>
    value.find((c) => c.protocol === protocolValue)?.rewritePath ?? "";

  return (
    <div className="space-y-1.5">
      {protocols.map((p) => (
        <div key={p.value} className="space-y-1">
          <label className="flex items-center gap-2 cursor-pointer text-sm">
            <Checkbox
              checked={isChecked(p.value)}
              onCheckedChange={(checked) =>
                handleToggle(p.value, checked === true)
              }
            />
            <span>{p.label}</span>
          </label>
          {showRewritePath && isChecked(p.value) && (
            <div className="ml-6 space-y-0.5">
              <Label className="text-xs text-muted-foreground">
                {t("channels.rewritePath")}
              </Label>
              <Input
                value={getRewritePath(p.value)}
                onChange={(e) =>
                  handleRewritePathChange(p.value, e.target.value)
                }
                placeholder={
                  PLACEHOLDER_PATHS[p.value] ??
                  t("channels.rewritePathPlaceholder")
                }
                className="font-mono h-7 text-xs"
              />
              <p className="text-[11px] text-muted-foreground">
                {t("channels.rewritePathHint")}
              </p>
            </div>
          )}
        </div>
      ))}
    </div>
  );
}
