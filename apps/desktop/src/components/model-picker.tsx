import { useState, useRef, useEffect, useMemo, useLayoutEffect } from "react";
import { createPortal } from "react-dom";
import { ChevronDown, Check } from "lucide-react";

/**
 * Props for the shared ModelPicker component.
 */
export interface ModelPickerProps {
  /** Currently selected value. */
  value: string;
  /** Callback when selection changes. */
  onChange: (value: string) => void;
  /** Provider/vendor list. */
  providers: { id: string; name: string }[];
  /** Model list with id, providerId, and clientName. */
  models: { id: string; providerId: string; clientName: string }[];
  /**
   * Available values filter. Content depends on mode:
   * - mode="id": array of model UUIDs
   * - mode="name": array of model clientName strings
   *
   * When omitted, all models are available.
   */
  availableModels?: string[];
  /** Value mode: "id" uses model UUID, "name" uses clientName. Default "id". */
  mode?: "id" | "name";
  /** Placeholder text for the trigger button. */
  placeholder?: string;
}

/**
 * Two-column model picker with vendor/provider filtering.
 *
 * Left column: provider list (hover/click to filter).
 * Right column: models for the selected provider.
 *
 * Supports two value modes:
 * - `"id"`: value/onChange uses model UUID
 * - `"name"`: value/onChange uses model clientName string
 */
export default function ModelPicker({
  value,
  onChange,
  providers,
  models,
  availableModels,
  mode = "id",
  placeholder = "选择模型",
}: ModelPickerProps): React.JSX.Element {
  const [open, setOpen] = useState(false);
  const [activeProvider, setActiveProvider] = useState<string | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const dropdownRef = useRef<HTMLDivElement>(null);
  const [dropdownPos, setDropdownPos] = useState<{ top: number; left: number }>({ top: 0, left: 0 });

  // Calculate dropdown position when opening
  useLayoutEffect(() => {
    if (open && containerRef.current) {
      const rect = containerRef.current.getBoundingClientRect();
      setDropdownPos({
        top: rect.bottom + 4,
        left: rect.left,
      });
    }
  }, [open]);

  // Build the available set for filtering
  const availableSet = useMemo(() => {
    if (!availableModels) return null;
    return new Set(availableModels);
  }, [availableModels]);

  // Get the match key for a model based on mode
  const getModelKey = useMemo(
    () =>
      (m: { id: string; clientName: string }): string =>
        mode === "id" ? m.id : m.clientName,
    [mode],
  );

  // Find the display name for the current value
  const displayValue = useMemo(() => {
    if (!value) return "";
    const model = models.find((m) => getModelKey(m) === value);
    return model ? model.clientName : value;
  }, [value, models, getModelKey]);

  // Build provider -> model list map (filtered by availableModels)
  const providerModels = useMemo(() => {
    const map = new Map<string, { id: string; clientName: string }[]>();
    for (const m of models) {
      if (availableSet && !availableSet.has(getModelKey(m))) continue;
      if (!map.has(m.providerId)) map.set(m.providerId, []);
      map.get(m.providerId)!.push({ id: m.id, clientName: m.clientName });
    }
    for (const arr of map.values()) {
      arr.sort((a, b) => a.clientName.localeCompare(b.clientName));
    }
    return map;
  }, [models, availableSet, getModelKey]);

  // Only show providers that have available models
  const filteredProviders = useMemo(
    () => providers.filter((p) => (providerModels.get(p.id)?.length ?? 0) > 0),
    [providers, providerModels],
  );

  // Set first provider as active when opening
  useEffect(() => {
    if (open && !activeProvider && filteredProviders.length > 0) {
      setActiveProvider(filteredProviders[0].id);
    }
  }, [open, activeProvider, filteredProviders]);

  // Close on outside click
  useEffect(() => {
    if (!open) return;
    const handler = (e: MouseEvent) => {
      const target = e.target as Node;
      // Check if click is outside both the trigger and the portal dropdown
      if (
        containerRef.current &&
        !containerRef.current.contains(target) &&
        dropdownRef.current &&
        !dropdownRef.current.contains(target)
      ) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, [open]);

  const currentModels = activeProvider
    ? (providerModels.get(activeProvider) ?? [])
    : [];

  return (
    <>
      <div ref={containerRef} className="relative">
        <button
          type="button"
          onClick={() => setOpen((o) => !o)}
          className="w-full h-7 px-2 text-xs font-mono bg-background border rounded-md
                     flex items-center justify-between hover:border-foreground/30
                     transition-colors text-left"
        >
          <span className={displayValue ? "" : "text-muted-foreground"}>
            {displayValue || placeholder}
          </span>
          <ChevronDown className="size-3 shrink-0 opacity-50" />
        </button>
      </div>

      {open && createPortal(
        <div
          ref={dropdownRef}
          className="fixed z-[9999] w-[420px] h-[280px] bg-popover border rounded-md
                     shadow-lg flex overflow-hidden"
          style={{ top: dropdownPos.top, left: dropdownPos.left }}
        >
          {/* Left: provider list */}
          <div className="w-[140px] border-r overflow-y-auto shrink-0 bg-muted/30">
            {filteredProviders.length === 0 ? (
              <div className="flex items-center justify-center h-full text-xs text-muted-foreground">
                无可用模型
              </div>
            ) : (
              filteredProviders.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={`w-full text-left px-2.5 py-1.5 text-xs truncate transition-colors
                    ${
                      activeProvider === p.id
                        ? "bg-accent text-accent-foreground font-medium"
                        : "hover:bg-accent/50 text-muted-foreground"
                    }`}
                  onMouseEnter={() => setActiveProvider(p.id)}
                  onClick={() => setActiveProvider(p.id)}
                >
                  {p.name}
                  <span className="ml-1 text-[10px] opacity-50">
                    {providerModels.get(p.id)?.length ?? 0}
                  </span>
                </button>
              ))
            )}
          </div>

          {/* Right: model list */}
          <div className="flex-1 overflow-y-auto">
            {currentModels.length === 0 ? (
              <div className="flex items-center justify-center h-full text-xs text-muted-foreground">
                无可用模型
              </div>
            ) : (
              currentModels.map((m) => {
                const key = getModelKey(m);
                const isSelected = value === key;
                return (
                  <button
                    key={key}
                    type="button"
                    className={`w-full text-left px-2.5 py-1.5 text-xs font-mono truncate transition-colors
                      ${
                        isSelected
                          ? "bg-primary/10 text-primary font-medium"
                          : "hover:bg-accent/50"
                      }`}
                    onClick={() => {
                      onChange(key);
                      setOpen(false);
                    }}
                  >
                    {m.clientName}
                    {isSelected && (
                      <Check className="size-3 inline-block ml-1" />
                    )}
                  </button>
                );
              })
            )}
          </div>
        </div>,
        document.body
      )}
    </>
  );
}
