import { createContext, useContext, useState, useCallback, useRef } from "react";
import { AlertCircle, CheckCircle, Info } from "lucide-react";

type ToastType = "error" | "success" | "info";

interface Toast {
  id: number;
  type: ToastType;
  message: string;
}

interface ToastContextType {
  toasts: Toast[];
  addToast: (type: ToastType, message: string) => void;
}

const ToastContext = createContext<ToastContextType | null>(null);

export function useToast(): ToastContextType {
  const context = useContext(ToastContext);
  if (!context) {
    throw new Error("useToast must be used within ToastProvider");
  }
  return context;
}

export function ToastProvider({ children }: { children: React.ReactNode }): React.JSX.Element {
  const [toasts, setToasts] = useState<Toast[]>([]);
  const counterRef = useRef(0);

  const addToast = useCallback((type: ToastType, message: string) => {
    counterRef.current += 1;
    const id = counterRef.current;
    setToasts(prev => [...prev, { id, type, message }]);
    // 5 秒后自动消失
    setTimeout(() => {
      setToasts(prev => prev.filter(t => t.id !== id));
    }, 5000);
  }, []);

  return (
    <ToastContext.Provider value={{ toasts, addToast }}>
      {children}
      <ToastContainer toasts={toasts} />
    </ToastContext.Provider>
  );
}

function ToastContainer({ toasts }: { toasts: Toast[] }): React.JSX.Element {
  return (
    <div className="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-sm">
      {toasts.map(toast => (
        <ToastItem key={toast.id} toast={toast} />
      ))}
    </div>
  );
}

function ToastItem({ toast }: { toast: Toast }): React.JSX.Element {
  const Icon = {
    error: AlertCircle,
    success: CheckCircle,
    info: Info,
  }[toast.type];

  const colors = {
    error: "border-red-500/50 bg-red-950/90 text-red-200",
    success: "border-emerald-500/50 bg-emerald-950/90 text-emerald-200",
    info: "border-brand-500/50 bg-brand-950/90 text-brand-200",
  }[toast.type];

  const iconColors = {
    error: "text-red-400",
    success: "text-emerald-400",
    info: "text-brand-400",
  }[toast.type];

  return (
    <div className={`flex items-start gap-3 rounded-lg border px-4 py-3 shadow-lg ${colors}`}>
      <Icon className={`h-5 w-5 shrink-0 mt-0.5 ${iconColors}`} />
      <p className="text-sm flex-1">{toast.message}</p>
    </div>
  );
}
