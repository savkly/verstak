import { createContext, useContext } from "react";
import type { Board } from "../api";
import type { Guard } from "./navGuard";
import type { Route } from "./route";

export interface AppContextValue {
  route: Route;
  /** `null`, пока список досок грузится. */
  boards: Board[] | null;
  /** Сколько пунктов в «Сегодня» (просроченные и сегодняшние); `null`, пока грузится. */
  todayCount: number | null;
  /** Перечитать список досок и счётчики после своих изменений. */
  refresh: () => void;
  navigate: (route: Route) => void;
  /** Назад по истории; если её нет — `fallback`. */
  goBack: (fallback?: Route) => void;
  openPalette: () => void;
  /** Экран с несохранёнными правками ставит стража: любой переход и закрытие окна спросят его. */
  registerGuard: (guard: Guard) => () => void;
  /** Спросить стража сейчас (например, перед переключением внутри экрана). */
  confirmLeave: () => Promise<boolean>;
}

export const AppContext = createContext<AppContextValue | null>(null);

export function useApp(): AppContextValue {
  const value = useContext(AppContext);
  if (!value) throw new Error("AppContext не подключён");
  return value;
}
