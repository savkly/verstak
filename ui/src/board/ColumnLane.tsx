import { useDroppable } from "@dnd-kit/core";
import { SortableContext, verticalListSortingStrategy } from "@dnd-kit/sortable";
import type { Column, Task, TaskCard, Template } from "../api";
import { plural } from "../shared/dates";
import { Icon } from "../shared/icons";
import { MenuButton, type MenuEntry } from "../shared/Menu";
import { SortableCard } from "./Card";
import { Composer } from "./Composer";
import { columnDropId } from "./reorder";

export interface LaneActions {
  openTask: (id: Task["id"]) => void;
  moveTask: (id: Task["id"], columnId: Column["id"]) => void;
  deleteTask: (card: TaskCard) => void;
  renameColumn: (column: Column) => void;
  toggleDone: (column: Column) => void;
  moveColumn: (column: Column, step: -1 | 1) => void;
  deleteColumn: (column: Column, cardCount: number) => void;
  createTask: (column: Column, title: string) => Promise<boolean>;
}

interface LaneProps {
  column: Column;
  cards: TaskCard[];
  columns: Column[];
  index: number;
  now: Date;
  templates: Template[];
  choice: string;
  onChoice: (value: string) => void;
  composerOpen: boolean;
  onComposer: (open: boolean) => void;
  actions: LaneActions;
}

export function ColumnLane({
  column,
  cards,
  columns,
  index,
  now,
  templates,
  choice,
  onChoice,
  composerOpen,
  onComposer,
  actions,
}: LaneProps) {
  const { setNodeRef, isOver } = useDroppable({ id: columnDropId(column.id) });
  const last = index === columns.length - 1;

  const deleteHint =
    columns.length === 1
      ? "Это последняя колонка доски"
      : cards.length > 0
        ? "Сначала перенесите задачи"
        : undefined;
  const entries: MenuEntry[] = [
    { label: "Переименовать…", onSelect: () => actions.renameColumn(column) },
    {
      label: column.is_done ? "Убрать признак «завершающая»" : "Сделать завершающей",
      onSelect: () => actions.toggleDone(column),
      ...(column.is_done ? {} : { hint: "Её чекбоксы не попадают в «Сегодня»" }),
    },
    { kind: "separator" },
    {
      label: "Сдвинуть влево",
      disabled: index === 0,
      onSelect: () => actions.moveColumn(column, -1),
    },
    { label: "Сдвинуть вправо", disabled: last, onSelect: () => actions.moveColumn(column, 1) },
    { kind: "separator" },
    {
      label: "Удалить…",
      danger: true,
      disabled: deleteHint !== undefined,
      ...(deleteHint ? { hint: deleteHint } : {}),
      onSelect: () => actions.deleteColumn(column, cards.length),
    },
  ];

  return (
    <section className="lane" aria-label={`Колонка «${column.name}»`}>
      <header className="lane-header">
        {column.is_done && <Icon name="check" size={14} className="lane-done" />}
        <h2 className="lane-name">{column.name}</h2>
        <span
          className="lane-count"
          title={`${cards.length} ${plural(cards.length, "задача", "задачи", "задач")}`}
        >
          {cards.length}
        </span>
        <MenuButton label={`Действия с колонкой «${column.name}»`} entries={entries} />
      </header>
      <div className={`lane-body${isOver ? " lane-over" : ""}`}>
        <SortableContext
          items={cards.map((card) => card.id)}
          strategy={verticalListSortingStrategy}
        >
          <div ref={setNodeRef} className="lane-cards">
            {cards.map((card) => (
              <SortableCard
                key={card.id}
                card={card}
                now={now}
                done={column.is_done}
                columns={columns}
                onOpen={() => actions.openTask(card.id)}
                onMove={(columnId) => actions.moveTask(card.id, columnId)}
                onDelete={() => actions.deleteTask(card)}
              />
            ))}
            {cards.length === 0 && !composerOpen && (
              <p className="lane-empty">Пусто. Перетащите карточку сюда.</p>
            )}
          </div>
        </SortableContext>
        <Composer
          open={composerOpen}
          onOpen={() => onComposer(true)}
          onClose={() => onComposer(false)}
          onCreate={(title) => actions.createTask(column, title)}
          templates={templates}
          choice={choice}
          onChoice={onChoice}
        />
      </div>
    </section>
  );
}
