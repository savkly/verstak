import type { Announcements, UniqueIdentifier } from "@dnd-kit/core";
import type { BoardView } from "../api";
import { containerOf, type Layout, layoutOf } from "./reorder";

export const SCREEN_READER_INSTRUCTIONS = {
  draggable:
    "Чтобы взять карточку, нажмите пробел. Стрелки перемещают её по колонкам и вверх-вниз, пробел или Enter кладёт на место, Escape отменяет.",
};

/** Объявления для озвучки перетаскивания: по-русски, с названием колонки и позицией. */
export function boardAnnouncements(view: BoardView, current: () => Layout | null): Announcements {
  const titles = new Map(view.columns.flatMap((c) => c.cards.map((card) => [card.id, card.title])));
  const names = new Map(view.columns.map((c) => [c.column.id, c.column.name]));
  const title = (id: UniqueIdentifier) => `«${titles.get(Number(id)) ?? "без названия"}»`;

  const where = (id: UniqueIdentifier): string => {
    const layout = current() ?? layoutOf(view);
    const column = containerOf(layout, id);
    if (column === null) return "";
    const ids = layout[column] ?? [];
    const index = ids.indexOf(Number(id));
    const place = index >= 0 ? `, позиция ${index + 1} из ${ids.length}` : ", в конец колонки";
    return `колонка «${names.get(column) ?? ""}»${place}`;
  };

  return {
    onDragStart: ({ active }) =>
      `Взяли карточку ${title(active.id)}. Стрелки — переместить, пробел — положить, Escape — отмена.`,
    onDragOver: ({ active, over }) =>
      over ? `Карточка ${title(active.id)}: ${where(over.id)}.` : undefined,
    onDragEnd: ({ active, over }) =>
      over
        ? `Карточка ${title(active.id)} перемещена: ${where(over.id)}.`
        : `Карточка ${title(active.id)} возвращена на место.`,
    onDragCancel: ({ active }) =>
      `Перемещение отменено. Карточка ${title(active.id)} на прежнем месте.`,
  };
}
