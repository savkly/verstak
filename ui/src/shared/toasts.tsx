import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useMemo,
  useRef,
  useState,
} from "react";
import { toApiError } from "../api";
import { Icon } from "./icons";
import "./toasts.css";

export interface ToastAction {
  label: string;
  onClick: () => void;
}

interface ToastItem {
  id: number;
  message: string;
  kind: "info" | "error";
  action?: ToastAction;
}

export interface Toasts {
  /** Короткое сообщение; с `action` держится дольше («Отменить»). */
  show: (message: string, action?: ToastAction) => void;
  /** Показывает ошибку любого вызова `Api` понятным текстом. */
  fail: (error: unknown, prefix?: string) => void;
}

const ToastContext = createContext<Toasts | null>(null);

export function useToasts(): Toasts {
  const toasts = useContext(ToastContext);
  if (!toasts) throw new Error("ToastProvider не подключён");
  return toasts;
}

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);
  const nextId = useRef(0);

  const dismiss = useCallback((id: number) => {
    setItems((current) => current.filter((item) => item.id !== id));
  }, []);

  const push = useCallback(
    (item: Omit<ToastItem, "id">, ms: number) => {
      nextId.current += 1;
      const id = nextId.current;
      setItems((current) => [...current.slice(-2), { ...item, id }]);
      window.setTimeout(() => dismiss(id), ms);
    },
    [dismiss],
  );

  const value = useMemo<Toasts>(
    () => ({
      show: (message, action) =>
        push({ message, kind: "info", ...(action ? { action } : {}) }, action ? 8000 : 4000),
      fail: (error, prefix) => {
        const { message } = toApiError(error);
        push({ message: prefix ? `${prefix} ${message}` : message, kind: "error" }, 8000);
      },
    }),
    [push],
  );

  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className="toasts" role="status" aria-live="polite">
        {items.map((item) => (
          <div key={item.id} className={`toast toast-${item.kind}`}>
            {item.kind === "error" && <Icon name="alert" />}
            <span className="toast-message">{item.message}</span>
            {item.action && (
              <button
                type="button"
                className="toast-action"
                onClick={() => {
                  item.action?.onClick();
                  dismiss(item.id);
                }}
              >
                {item.action.label}
              </button>
            )}
            <button
              type="button"
              className="toast-close"
              aria-label="Закрыть сообщение"
              onClick={() => dismiss(item.id)}
            >
              <Icon name="close" size={12} />
            </button>
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}
