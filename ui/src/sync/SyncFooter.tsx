import { useCallback, useState } from "react";
import { api } from "../api";
import { formatSynced } from "../shared/dates";
import { Icon } from "../shared/icons";
import { useToasts } from "../shared/toasts";
import { useLive } from "../shared/useLive";
import { useNow } from "../shared/useNow";
import "./sync.css";

/** Состояние синхронизации с «Напоминаниями» внизу боковой панели. */
export function SyncFooter() {
  const toasts = useToasts();
  const now = useNow();
  const load = useCallback(() => api.syncStatus(), []);
  const { data: status, error, reload } = useLive(load, { pollMs: 30_000 });
  const [busy, setBusy] = useState(false);

  const act = (work: () => Promise<unknown>, failPrefix: string) => {
    setBusy(true);
    work()
      .catch((e: unknown) => toasts.fail(e, failPrefix))
      .finally(() => {
        setBusy(false);
        reload();
      });
  };

  if (!status) {
    return (
      <div className="sync">
        <span className="sync-title">Напоминания</span>
        <span className="sync-line">{error ? "Состояние недоступно" : "Проверяем…"}</span>
        {error !== null && (
          <button type="button" className="sync-link" onClick={reload}>
            Повторить
          </button>
        )}
      </div>
    );
  }

  const connect = () => act(() => api.setSyncEnabled(true), "Не удалось подключить «Напоминания».");
  const retry = () => act(() => api.syncNow(), "Синхронизация не удалась.");

  if (!status.enabled) {
    const denied = status.reminders === "denied";
    return (
      <div className="sync">
        <span className="sync-title">Напоминания</span>
        <span className="sync-line">
          {denied
            ? "Нет доступа. Разрешите его в Системных настройках → Конфиденциальность → Напоминания."
            : "Синхронизация выключена"}
        </span>
        <button type="button" className="btn sync-btn" disabled={busy} onClick={connect}>
          {denied ? "Попробовать снова" : "Подключить"}
        </button>
      </div>
    );
  }

  if (status.last_error) {
    return (
      <div className="sync sync-error" role="alert">
        <span className="sync-title">
          <Icon name="alert" size={12} /> Напоминания
        </span>
        <span className="sync-line">{status.last_error}</span>
        <button type="button" className="btn sync-btn" disabled={busy} onClick={retry}>
          Повторить
        </button>
      </div>
    );
  }

  return (
    <div className="sync">
      <span className="sync-title">Напоминания</span>
      <span className="sync-row">
        <span className="sync-line">
          {status.last_sync ? formatSynced(status.last_sync, now) : "Ещё не синхронизировано"}
        </span>
        <button
          type="button"
          className="icon-btn"
          aria-label="Синхронизировать сейчас"
          title="Синхронизировать сейчас"
          disabled={busy}
          onClick={retry}
        >
          <Icon name="sync" size={14} />
        </button>
      </span>
    </div>
  );
}
