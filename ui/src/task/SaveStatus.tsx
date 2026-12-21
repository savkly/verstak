import { toApiError } from "../api";
import type { AutosaveState } from "./autosave";

interface Props {
  state: AutosaveState;
  onRetry: () => void;
}

/** Тихий статус сохранения в шапке. */
export function SaveStatus({ state, onRetry }: Props) {
  switch (state.status) {
    case "saving":
    case "dirty":
      return (
        <span className="task-status" role="status">
          Сохраняю…
        </span>
      );
    case "error":
      return (
        <span className="task-status task-status-error" role="status">
          Не сохранено: {toApiError(state.error).message}
          <button type="button" className="btn btn-quiet" onClick={onRetry}>
            Повторить
          </button>
        </span>
      );
    case "conflict":
      return (
        <span className="task-status task-status-error" role="status">
          Не сохранено: есть чужие изменения
        </span>
      );
    default:
      return (
        <span className="task-status" role="status">
          Сохранено
        </span>
      );
  }
}
