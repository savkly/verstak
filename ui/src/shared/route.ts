import type { BoardId, TaskId } from "../api";

/** Куда смотрит окно. Роутера нет: состояние живёт в `App`. */
export type Route =
  /** Ничего не выбрано: покажем первую доску. */
  | { name: "start" }
  | { name: "today" }
  | { name: "calendar" }
  | { name: "board"; boardId: BoardId }
  | { name: "templates"; boardId: BoardId }
  | { name: "task"; taskId: TaskId };

export interface NavState {
  route: Route;
  /** Пройденные экраны, последний — самый недавний. */
  history: Route[];
}

export type NavAction =
  | { type: "go"; route: Route }
  | { type: "back" }
  /** Вернуться на `route`: если он предыдущий — шаг назад, иначе заменить текущий. */
  | { type: "backTo"; route: Route };

const HISTORY_LIMIT = 50;

export function sameRoute(a: Route, b: Route): boolean {
  if (a.name !== b.name) return false;
  switch (a.name) {
    case "board":
    case "templates":
      return b.name === a.name && a.boardId === b.boardId;
    case "task":
      return b.name === "task" && a.taskId === b.taskId;
    default:
      return true;
  }
}

export function navReducer(state: NavState, action: NavAction): NavState {
  switch (action.type) {
    case "go":
      if (sameRoute(state.route, action.route)) return state;
      return {
        route: action.route,
        history: [...state.history, state.route].slice(-HISTORY_LIMIT),
      };
    case "back": {
      const previous = state.history.at(-1);
      if (!previous) return state;
      return { route: previous, history: state.history.slice(0, -1) };
    }
    case "backTo": {
      const previous = state.history.at(-1);
      if (previous && sameRoute(previous, action.route)) {
        return { route: previous, history: state.history.slice(0, -1) };
      }
      return { route: action.route, history: state.history };
    }
  }
}
