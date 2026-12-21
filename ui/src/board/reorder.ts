import type { BoardView, ColumnId, TaskId } from "../api";

/** Порядок карточек по колонкам: id колонки → id задач сверху вниз. */
export type Layout = Record<ColumnId, TaskId[]>;

export interface Position {
  columnId: ColumnId;
  index: number;
}

/** Колонка принимает карточки как зона сброса; у карточек в dnd-kit числовые id, у колонок — строки. */
const COLUMN_PREFIX = "column:";

export function columnDropId(id: ColumnId): string {
  return `${COLUMN_PREFIX}${id}`;
}

function parseColumnDropId(id: string | number): ColumnId | null {
  if (typeof id !== "string" || !id.startsWith(COLUMN_PREFIX)) return null;
  const value = Number(id.slice(COLUMN_PREFIX.length));
  return Number.isInteger(value) ? value : null;
}

export function layoutOf(view: BoardView): Layout {
  const layout: Layout = {};
  for (const { column, cards } of view.columns) {
    layout[column.id] = cards.map((card) => card.id);
  }
  return layout;
}

/** Колонка, в которой лежит карточка `id`, или сама колонка, если `id` — её зона сброса. */
export function containerOf(layout: Layout, id: string | number): ColumnId | null {
  const column = parseColumnDropId(id);
  if (column !== null) return column in layout ? column : null;
  for (const [columnId, ids] of Object.entries(layout)) {
    if (ids.includes(Number(id))) return Number(columnId);
  }
  return null;
}

export function positionOf(layout: Layout, taskId: TaskId): Position | null {
  const columnId = containerOf(layout, taskId);
  if (columnId === null) return null;
  return { columnId, index: layout[columnId]?.indexOf(taskId) ?? -1 };
}

/**
 * Куда встанет карточка `active`, если её отпустить над `over` (карточкой или зоной колонки).
 * `below` — карточка ниже середины `over`: тогда она встаёт после неё (только между колонками;
 * внутри колонки порядок задаёт позиция `over`, как в `arrayMove`).
 * Если ничего не меняется, возвращает тот же объект.
 */
export function moveCard(
  layout: Layout,
  active: TaskId,
  over: string | number,
  below: boolean,
): Layout {
  const from = containerOf(layout, active);
  const to = containerOf(layout, over);
  if (from === null || to === null) return layout;
  const source = layout[from] ?? [];
  const target = layout[to] ?? [];
  const activeIndex = source.indexOf(active);
  const overIsColumn = parseColumnDropId(over) !== null;

  if (from === to) {
    const overIndex = overIsColumn ? source.length - 1 : source.indexOf(Number(over));
    if (overIndex < 0 || overIndex === activeIndex) return layout;
    const next = [...source];
    next.splice(activeIndex, 1);
    next.splice(overIndex, 0, active);
    return { ...layout, [from]: next };
  }

  const without = source.filter((id) => id !== active);
  const overIndex = overIsColumn ? -1 : target.indexOf(Number(over));
  const at = overIsColumn || overIndex < 0 ? target.length : overIndex + (below ? 1 : 0);
  const inserted = [...target.slice(0, at), active, ...target.slice(at)];
  return { ...layout, [from]: without, [to]: inserted };
}

/** Применяет порядок к данным доски: карточки переставлены и знают свою новую колонку. */
export function applyLayout(view: BoardView, layout: Layout): BoardView {
  const cards = new Map(
    view.columns.flatMap((entry) => entry.cards.map((card) => [card.id, card])),
  );
  return {
    ...view,
    columns: view.columns.map((entry) => ({
      column: entry.column,
      cards: (layout[entry.column.id] ?? []).flatMap((id) => {
        const card = cards.get(id);
        return card ? [{ ...card, column_id: entry.column.id }] : [];
      }),
    })),
  };
}

export function samePosition(a: Position | null, b: Position | null): boolean {
  return a?.columnId === b?.columnId && a?.index === b?.index;
}
