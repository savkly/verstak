import { useSortable } from "@dnd-kit/sortable";
import type { Column, TaskCard } from "../api";
import { DueTape } from "../shared/DueTape";
import { Icon } from "../shared/icons";
import { MenuButton, type MenuEntry } from "../shared/Menu";

interface CardBodyProps {
  card: TaskCard;
  now: Date;
  /** Колонка завершающая: карточка приглушена. */
  done: boolean;
}

/** Лист бумаги: заголовок, лента со сроком, счётчик чекбоксов. */
export function CardBody({ card, now, done }: CardBodyProps) {
  const allDone = card.items_total > 0 && card.items_done === card.items_total;
  return (
    <>
      {card.next_due && !done && (
        <span className="card-tape">
          <DueTape due={card.next_due} now={now} />
        </span>
      )}
      <span className="card-title">{card.title}</span>
      {(card.items_total > 0 || card.from_event) && (
        <span className="card-meta">
          {card.items_total > 0 && (
            <span
              className={`card-count${allDone ? " card-count-done" : ""}`}
              title={`Выполнено ${card.items_done} из ${card.items_total}`}
            >
              <Icon name="check" size={12} />
              {card.items_done}/{card.items_total}
            </span>
          )}
          {card.from_event && (
            <span className="card-event" title="Создана из встречи">
              <Icon name="calendar" size={12} />
              встреча
            </span>
          )}
        </span>
      )}
    </>
  );
}

interface CardProps extends CardBodyProps {
  columns: Column[];
  onOpen: () => void;
  onMove: (columnId: number) => void;
  onDelete: () => void;
}

export function SortableCard({ card, now, done, columns, onOpen, onMove, onDelete }: CardProps) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({
    id: card.id,
  });

  const entries: MenuEntry[] = [
    { label: "Открыть", onSelect: onOpen },
    { kind: "separator" },
    { kind: "heading", label: "Переместить в" },
    ...columns.map((column) => ({
      label: column.name,
      checked: column.id === card.column_id,
      disabled: column.id === card.column_id,
      onSelect: () => onMove(column.id),
    })),
    { kind: "separator" },
    { label: "Удалить…", danger: true, onSelect: onDelete },
  ];

  return (
    // biome-ignore lint/a11y/useSemanticElements: внутри карточки есть меню-кнопка, а роль и клавиатуру перетаскивания задаёт dnd-kit
    <div
      ref={setNodeRef}
      className={`card${isDragging ? " card-ghost" : ""}${done ? " card-done" : ""}`}
      style={{
        transform: transform
          ? `translate3d(${Math.round(transform.x)}px, ${Math.round(transform.y)}px, 0)`
          : undefined,
        transition,
      }}
      {...attributes}
      role="button"
      tabIndex={0}
      aria-roledescription="перетаскиваемая карточка"
      aria-label={card.title}
      {...listeners}
      onClick={onOpen}
      onKeyDown={(event) => {
        if (event.key === "Enter" && event.target === event.currentTarget) {
          event.preventDefault();
          onOpen();
          return;
        }
        listeners?.onKeyDown?.(event);
      }}
    >
      <CardBody card={card} now={now} done={done} />
      <span className="card-menu">
        <MenuButton label={`Действия с карточкой «${card.title}»`} entries={entries} />
      </span>
    </div>
  );
}
