import type { ReactNode } from "react";
import { toApiError } from "../api";
import { Icon } from "./icons";
import "./states.css";

/** Загрузка. Показывается не сразу, чтобы быстрые ответы не мигали. */
export function LoadingState({ label = "Загрузка…" }: { label?: string }) {
  return (
    <div className="state state-loading" role="status">
      <span className="spinner" aria-hidden="true" />
      <span>{label}</span>
    </div>
  );
}

interface EmptyStateProps {
  title: string;
  hint?: string;
  action?: ReactNode;
}

/** Пустой экран: что тут будет и что сделать дальше. */
export function EmptyState({ title, hint, action }: EmptyStateProps) {
  return (
    <div className="state">
      <p className="state-title">{title}</p>
      {hint && <p className="state-hint">{hint}</p>}
      {action}
    </div>
  );
}

interface ErrorStateProps {
  error: unknown;
  onRetry?: () => void;
  title?: string;
}

export function ErrorState({ error, onRetry, title = "Не удалось загрузить" }: ErrorStateProps) {
  return (
    <div className="state" role="alert">
      <Icon name="alert" size={20} className="state-icon" />
      <p className="state-title">{title}</p>
      <p className="state-hint">{toApiError(error).message}</p>
      {onRetry && (
        <button type="button" className="btn" onClick={onRetry}>
          Повторить
        </button>
      )}
    </div>
  );
}
