import {
  type CollisionDetection,
  closestCorners,
  DndContext,
  type DragEndEvent,
  type DragOverEvent,
  DragOverlay,
  type DragStartEvent,
  KeyboardSensor,
  PointerSensor,
  pointerWithin,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import { useCallback, useEffect, useMemo, useState } from "react";
import { api, type BoardId, type Column, type TaskCard } from "../api";
import { useApp } from "../shared/AppContext";
import { plural } from "../shared/dates";
import { useDialogs } from "../shared/dialogs";
import { Icon } from "../shared/icons";
import { MenuButton, type MenuEntry } from "../shared/Menu";
import { openDialog } from "../shared/navGuard";
import { Screen } from "../shared/Screen";
import { EmptyState, ErrorState, LoadingState } from "../shared/states";
import { choiceFromValue, validChoiceValue } from "../shared/templateChoice";
import { useToasts } from "../shared/toasts";
import { useLive } from "../shared/useLive";
import { useNow } from "../shared/useNow";
import { AddColumn } from "./AddColumn";
import { boardAnnouncements, SCREEN_READER_INSTRUCTIONS } from "./announce";
import { CardBody } from "./Card";
import { ColumnLane, type LaneActions } from "./ColumnLane";
import { boardKeyboardCoordinates } from "./keyboard";
import {
  applyLayout,
  columnDropId,
  containerOf,
  type Layout,
  layoutOf,
  moveCard,
  type Position,
  positionOf,
  samePosition,
} from "./reorder";
import "./board.css";

interface DragState {
  activeId: number;
  layout: Layout;
  origin: Position | null;
}

/** Указатель внутри карточки или колонки — они; иначе ближайший угол (клавиатура). */
const collision: CollisionDetection = (args) => {
  const within = pointerWithin(args);
  return within.length > 0 ? within : closestCorners(args);
};

export function BoardScreen({ boardId }: { boardId: BoardId }) {
  const { navigate, refresh } = useApp();
  const toasts = useToasts();
  const dialogs = useDialogs();
  const now = useNow();

  const [drag, setDrag] = useState<DragState | null>(null);
  const [moving, setMoving] = useState(0);
  const [composerColumn, setComposerColumn] = useState<number | null>(null);
  const [choice, setChoice] = useState("default");

  const loadView = useCallback(() => api.boardView(boardId), [boardId]);
  const loadTemplates = useCallback(() => api.templates(boardId), [boardId]);
  const live = useLive(loadView, { paused: drag !== null || moving > 0 });
  const templates = useLive(loadTemplates).data ?? [];
  const { data: view, reload, mutate } = live;
  const validChoice = validChoiceValue(choice, templates);

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 6 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: boardKeyboardCoordinates,
      keyboardCodes: { start: ["Space"], cancel: ["Escape"], end: ["Space", "Enter"] },
    }),
  );

  const layout = useMemo(() => drag?.layout ?? (view ? layoutOf(view) : {}), [drag, view]);
  const cards = useMemo(
    () =>
      new Map(view?.columns.flatMap((entry) => entry.cards.map((card) => [card.id, card])) ?? []),
    [view],
  );
  const columns = useMemo(() => view?.columns.map((entry) => entry.column) ?? [], [view]);
  const firstColumnId = columns[0]?.id ?? null;

  // ⌘N — новая задача в первой колонке.
  useEffect(() => {
    if (firstColumnId === null) return;
    const onKey = (event: KeyboardEvent) => {
      if (
        event.metaKey &&
        !event.shiftKey &&
        !event.altKey &&
        event.key.toLowerCase() === "n" &&
        !openDialog()
      ) {
        event.preventDefault();
        setComposerColumn(firstColumnId);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [firstColumnId]);

  /** Применяет перенос сразу, отправляет его в базу и при ошибке возвращает прежнее. */
  const commitMove = (taskId: number, next: Layout) => {
    const position = positionOf(next, taskId);
    if (!position) return;
    mutate((current) => applyLayout(current, next));
    setMoving((n) => n + 1);
    api
      .moveTask(taskId, position.columnId, position.index)
      .then(() => refresh())
      .catch((e: unknown) => toasts.fail(e, "Не удалось переместить карточку."))
      .finally(() => {
        setMoving((n) => n - 1);
        reload();
      });
  };

  const onDragStart = (event: DragStartEvent) => {
    if (!view) return;
    const start = layoutOf(view);
    const activeId = Number(event.active.id);
    setDrag({ activeId, layout: start, origin: positionOf(start, activeId) });
  };

  const isBelow = (event: DragOverEvent | DragEndEvent): boolean => {
    const rect = event.active.rect.current.translated;
    return !!event.over && !!rect && rect.top > event.over.rect.top + event.over.rect.height / 2;
  };

  const onDragOver = (event: DragOverEvent) => {
    const { over } = event;
    if (!over) return;
    const below = isBelow(event);
    setDrag((current) => {
      if (!current) return current;
      const from = containerOf(current.layout, current.activeId);
      const to = containerOf(current.layout, over.id);
      if (from === null || to === null || from === to) return current;
      const next = moveCard(current.layout, current.activeId, over.id, below);
      return next === current.layout ? current : { ...current, layout: next };
    });
  };

  const onDragEnd = (event: DragEndEvent) => {
    const current = drag;
    setDrag(null);
    if (!current || !event.over) return;
    const next = moveCard(current.layout, current.activeId, event.over.id, isBelow(event));
    if (!samePosition(positionOf(next, current.activeId), current.origin)) {
      commitMove(current.activeId, next);
    }
  };

  const actions: LaneActions = {
    openTask: (taskId) => navigate({ name: "task", taskId }),
    moveTask: (taskId, columnId) => {
      if (!view) return;
      commitMove(taskId, moveCard(layoutOf(view), taskId, columnDropId(columnId), false));
    },
    deleteTask: (card: TaskCard) => {
      dialogs
        .confirm({
          title: `Удалить задачу «${card.title}»?`,
          message: "Задача и её чекбоксы будут удалены. Это нельзя отменить.",
          confirmLabel: "Удалить задачу",
          danger: true,
        })
        .then((ok) => (ok ? api.deleteTask(card.id).then(() => refresh()) : undefined))
        .catch((e: unknown) => toasts.fail(e, "Не удалось удалить задачу."))
        .finally(reload);
    },
    renameColumn: (column: Column) => {
      dialogs
        .prompt({
          title: "Переименовать колонку",
          label: "Название",
          initial: column.name,
          confirmLabel: "Переименовать",
        })
        .then((name) => (name ? api.updateColumn(column.id, { name }) : undefined))
        .catch((e: unknown) => toasts.fail(e, "Не удалось переименовать колонку."))
        .finally(reload);
    },
    toggleDone: (column: Column) => {
      api
        .updateColumn(column.id, { is_done: !column.is_done })
        .then(() => refresh())
        .catch((e: unknown) => toasts.fail(e, "Не удалось изменить колонку."))
        .finally(reload);
    },
    moveColumn: (column: Column, step: -1 | 1) => {
      const index = columns.findIndex((c) => c.id === column.id) + step;
      if (index < 0 || index >= columns.length) return;
      mutate((current) => {
        const list = [...current.columns];
        const [moved] = list.splice(index - step, 1);
        if (moved) list.splice(index, 0, moved);
        return { ...current, columns: list };
      });
      api
        .moveColumn(column.id, index)
        .catch((e: unknown) => toasts.fail(e, "Не удалось сдвинуть колонку."))
        .finally(reload);
    },
    deleteColumn: (column: Column) => {
      dialogs
        .confirm({
          title: `Удалить колонку «${column.name}»?`,
          message: "Колонка пуста, задачи не пострадают.",
          confirmLabel: "Удалить колонку",
          danger: true,
        })
        .then((ok) => (ok ? api.deleteColumn(column.id) : undefined))
        .catch((e: unknown) => toasts.fail(e, "Не удалось удалить колонку."))
        .finally(reload);
    },
    createTask: (column: Column, title: string) =>
      api
        .createTask(column.id, title, choiceFromValue(validChoice))
        .then(() => {
          refresh();
          reload();
          return true;
        })
        .catch((e: unknown) => {
          toasts.fail(e, "Не удалось создать задачу.");
          return false;
        }),
  };

  const addColumn = (name: string) =>
    api
      .createColumn(boardId, { name, is_done: false })
      .then(() => {
        reload();
        return true;
      })
      .catch((e: unknown) => {
        toasts.fail(e, "Не удалось добавить колонку.");
        return false;
      });

  const boardEntries: MenuEntry[] = [
    {
      label: "Переименовать доску…",
      onSelect: () => {
        dialogs
          .prompt({
            title: "Переименовать доску",
            label: "Название",
            initial: view?.board.name ?? "",
            confirmLabel: "Переименовать",
          })
          .then((name) => (name ? api.renameBoard(boardId, name) : undefined))
          .catch((e: unknown) => toasts.fail(e, "Не удалось переименовать доску."))
          .finally(() => {
            refresh();
            reload();
          });
      },
    },
    { label: "Шаблоны…", onSelect: () => navigate({ name: "templates", boardId }) },
    { kind: "separator" },
    {
      label: "Удалить доску…",
      danger: true,
      onSelect: () => {
        dialogs
          .confirm({
            title: `Удалить доску «${view?.board.name ?? ""}»?`,
            message: "Вместе с доской удалятся её колонки, задачи и шаблоны. Это нельзя отменить.",
            confirmLabel: "Удалить доску",
            danger: true,
          })
          .then((ok) => {
            if (!ok) return undefined;
            return api.deleteBoard(boardId).then(() => {
              refresh();
              navigate({ name: "start" });
            });
          })
          .catch((e: unknown) => toasts.fail(e, "Не удалось удалить доску."));
      },
    },
  ];

  const open = view?.board.open_tasks ?? 0;
  const activeCard = drag ? cards.get(drag.activeId) : undefined;
  const activeColumn = drag ? containerOf(layout, drag.activeId) : null;
  const announcements = useMemo(
    () => (view ? boardAnnouncements(view, () => drag?.layout ?? null) : undefined),
    [view, drag],
  );

  return (
    <Screen
      title={view?.board.name ?? "Доска"}
      subtitle={
        view
          ? `${open} ${plural(open, "открытая задача", "открытые задачи", "открытых задач")}`
          : ""
      }
      bleed
      actions={
        view && (
          <>
            <button
              type="button"
              className="btn btn-quiet"
              onClick={() => navigate({ name: "templates", boardId })}
            >
              <Icon name="template" size={14} /> Шаблоны
            </button>
            <MenuButton label="Меню доски" entries={boardEntries} />
          </>
        )
      }
    >
      {live.loading ? (
        <LoadingState />
      ) : !view ? (
        <ErrorState error={live.error} onRetry={reload} />
      ) : columns.length === 0 ? (
        <EmptyState
          title="В доске нет колонок"
          hint="Добавьте первую колонку."
          action={<AddColumn onCreate={addColumn} />}
        />
      ) : (
        <DndContext
          sensors={sensors}
          collisionDetection={collision}
          accessibility={{
            screenReaderInstructions: SCREEN_READER_INSTRUCTIONS,
            ...(announcements ? { announcements } : {}),
          }}
          onDragStart={onDragStart}
          onDragOver={onDragOver}
          onDragEnd={onDragEnd}
          onDragCancel={() => setDrag(null)}
        >
          <div className="mat">
            <div className="mat-columns">
              {view.columns.map(({ column }, index) => (
                <ColumnLane
                  key={column.id}
                  column={column}
                  cards={(layout[column.id] ?? []).flatMap((id) => {
                    const card = cards.get(id);
                    return card ? [card] : [];
                  })}
                  columns={columns}
                  index={index}
                  now={now}
                  templates={templates}
                  choice={validChoice}
                  onChoice={setChoice}
                  composerOpen={composerColumn === column.id}
                  onComposer={(isOpen) => setComposerColumn(isOpen ? column.id : null)}
                  actions={actions}
                />
              ))}
              <AddColumn onCreate={addColumn} />
            </div>
          </div>
          <DragOverlay>
            {activeCard && (
              <div className="card card-overlay">
                <CardBody
                  card={activeCard}
                  now={now}
                  done={columns.find((c) => c.id === activeColumn)?.is_done ?? false}
                />
              </div>
            )}
          </DragOverlay>
        </DndContext>
      )}
    </Screen>
  );
}
