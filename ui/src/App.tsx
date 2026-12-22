import { useCallback, useEffect, useMemo, useReducer, useState } from "react";
import { api } from "./api";
import { BoardScreen } from "./board/BoardScreen";
import { NewBoardDialog } from "./board/NewBoardDialog";
import { CalendarScreen } from "./calendar/CalendarScreen";
import { AppContext, type AppContextValue } from "./shared/AppContext";
import { DialogProvider } from "./shared/dialogs";
import { createGuardRegistry, openDialog } from "./shared/navGuard";
import { type NavAction, navReducer, type Route } from "./shared/route";
import { Screen } from "./shared/Screen";
import { EmptyState, ErrorState, LoadingState } from "./shared/states";
import { ToastProvider } from "./shared/toasts";
import { useLive } from "./shared/useLive";
import { CommandPalette } from "./shell/CommandPalette";
import { Sidebar } from "./shell/Sidebar";
import { TaskPage } from "./task/TaskPage";
import { TemplatesScreen } from "./templates/TemplatesScreen";
import { TodayScreen } from "./today/TodayScreen";
import "./shared/controls.css";

export function App() {
  return (
    <ToastProvider>
      <DialogProvider>
        <Shell />
      </DialogProvider>
    </ToastProvider>
  );
}

const loadBoards = () => api.boards();
const loadAgendaToday = () => api.agenda(0);

function Shell() {
  const [nav, dispatch] = useReducer(navReducer, { route: { name: "start" }, history: [] });
  const boardsLive = useLive(loadBoards);
  const todayLive = useLive(loadAgendaToday);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [newBoardOpen, setNewBoardOpen] = useState(false);

  const boards = boardsLive.data;
  const reloadBoards = boardsLive.reload;
  const reloadToday = todayLive.reload;

  // «Начало» — первая доска; удалённая доска тоже возвращает к началу.
  const route: Route =
    nav.route.name === "start" && boards?.[0]
      ? { name: "board", boardId: boards[0].id }
      : (nav.route.name === "board" || nav.route.name === "templates") &&
          boards &&
          !boards.some(
            (b) =>
              b.id ===
              (nav.route.name === "board" || nav.route.name === "templates"
                ? nav.route.boardId
                : -1),
          )
        ? { name: "start" }
        : nav.route;

  const guards = useMemo(createGuardRegistry, []);
  /** Любой переход сначала спрашивает стража экрана (несохранённые правки). */
  const guarded = useCallback(
    (action: NavAction) => {
      guards
        .allow()
        .then((ok) => {
          if (ok) dispatch(action);
        })
        .catch(() => dispatch(action));
    },
    [guards],
  );
  const navigate = useCallback((to: Route) => guarded({ type: "go", route: to }), [guarded]);
  const goBack = useCallback(
    (fallback?: Route) =>
      guarded(fallback ? { type: "backTo", route: fallback } : { type: "back" }),
    [guarded],
  );
  const refresh = useCallback(() => {
    reloadBoards();
    reloadToday();
  }, [reloadBoards, reloadToday]);

  const context = useMemo<AppContextValue>(
    () => ({
      route,
      boards,
      todayCount: todayLive.data?.length ?? null,
      refresh,
      navigate,
      goBack,
      openPalette: () => setPaletteOpen(true),
      registerGuard: guards.register,
      confirmLeave: guards.allow,
    }),
    [route, boards, todayLive.data, refresh, navigate, goBack, guards],
  );

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!event.metaKey || event.altKey || event.shiftKey) return;
      // Пока открыт диалог, клавиши экрана молчат; палитру можно закрыть тем же ⌘K.
      const dialog = openDialog();
      if (event.key.toLowerCase() === "k") {
        if (dialog && !dialog.classList.contains("palette")) return;
        event.preventDefault();
        setPaletteOpen((open) => !open);
      } else if (event.key === "[") {
        if (dialog) return;
        event.preventDefault();
        goBack();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [goBack]);

  // Закрытие окна тоже спрашивает стража.
  useEffect(() => api.onCloseRequested(guards.allow), [guards]);

  return (
    <AppContext.Provider value={context}>
      <div className="app">
        <Sidebar onNewBoard={() => setNewBoardOpen(true)} />
        <main className="app-main">
          {route.name === "start" && (
            <Start
              loading={boardsLive.loading}
              error={boardsLive.error}
              onRetry={reloadBoards}
              onNewBoard={() => setNewBoardOpen(true)}
            />
          )}
          {route.name === "today" && <TodayScreen />}
          {route.name === "calendar" && <CalendarScreen />}
          {route.name === "board" && <BoardScreen key={route.boardId} boardId={route.boardId} />}
          {route.name === "templates" && (
            <TemplatesScreen key={route.boardId} boardId={route.boardId} />
          )}
          {route.name === "task" && (
            <TaskPage
              key={route.taskId}
              taskId={route.taskId}
              onBack={(boardId) => {
                refresh();
                goBack(boardId === null ? undefined : { name: "board", boardId });
              }}
            />
          )}
        </main>
      </div>
      {paletteOpen && <CommandPalette onClose={() => setPaletteOpen(false)} />}
      {newBoardOpen && (
        <NewBoardDialog
          onClose={() => setNewBoardOpen(false)}
          onCreated={(board) => {
            setNewBoardOpen(false);
            refresh();
            navigate({ name: "board", boardId: board.id });
          }}
        />
      )}
    </AppContext.Provider>
  );
}

interface StartProps {
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  onNewBoard: () => void;
}

/** Экран, пока доски не загрузились или их ещё нет. */
function Start({ loading, error, onRetry, onNewBoard }: StartProps) {
  return (
    <Screen title="Верстак">
      {loading ? (
        <LoadingState />
      ) : error ? (
        <ErrorState error={error} onRetry={onRetry} />
      ) : (
        <EmptyState
          title="Создайте первую доску"
          hint="На доске задачи лежат по колонкам: например «Сделать», «В работе», «Готово»."
          action={
            <button type="button" className="btn btn-primary" onClick={onNewBoard}>
              Создать доску
            </button>
          }
        />
      )}
    </Screen>
  );
}
