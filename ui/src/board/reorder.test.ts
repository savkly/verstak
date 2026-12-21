import { describe, expect, it } from "vitest";
import type { BoardView } from "../api";
import {
  applyLayout,
  columnDropId,
  containerOf,
  type Layout,
  layoutOf,
  moveCard,
  positionOf,
} from "./reorder";

const layout: Layout = { 1: [10, 11, 12], 2: [20], 3: [] };

describe("moveCard", () => {
  it("переставляет внутри колонки вниз и вверх", () => {
    expect(moveCard(layout, 10, 12, false)[1]).toEqual([11, 12, 10]);
    expect(moveCard(layout, 12, 10, false)[1]).toEqual([12, 10, 11]);
  });

  it("не меняет раскладку, если карточка над собой", () => {
    expect(moveCard(layout, 11, 11, false)).toBe(layout);
  });

  it("переносит в другую колонку перед карточкой или после неё", () => {
    expect(moveCard(layout, 10, 20, false)).toEqual({ 1: [11, 12], 2: [10, 20], 3: [] });
    expect(moveCard(layout, 10, 20, true)).toEqual({ 1: [11, 12], 2: [20, 10], 3: [] });
  });

  it("переносит в пустую колонку через её зону сброса", () => {
    expect(moveCard(layout, 20, columnDropId(3), false)).toEqual({
      1: [10, 11, 12],
      2: [],
      3: [20],
    });
  });

  it("зона своей колонки ставит карточку в конец", () => {
    expect(moveCard(layout, 10, columnDropId(1), false)[1]).toEqual([11, 12, 10]);
  });

  it("не трогает исходный объект и игнорирует неизвестные id", () => {
    moveCard(layout, 10, 20, false);
    expect(layout[1]).toEqual([10, 11, 12]);
    expect(moveCard(layout, 99, 20, false)).toBe(layout);
    expect(moveCard(layout, 10, 99, false)).toBe(layout);
  });
});

describe("поиск", () => {
  it("находит колонку и позицию", () => {
    expect(containerOf(layout, 12)).toBe(1);
    expect(containerOf(layout, columnDropId(3))).toBe(3);
    expect(containerOf(layout, columnDropId(9))).toBeNull();
    expect(positionOf(layout, 20)).toEqual({ columnId: 2, index: 0 });
  });
});

describe("applyLayout", () => {
  it("переставляет карточки в данных доски и обновляет column_id", () => {
    const card = (id: number, column_id: number) => ({
      id,
      column_id,
      title: `t${id}`,
      items_total: 0,
      items_done: 0,
      next_due: null,
      from_event: false,
    });
    const column = (id: number) => ({ id, board_id: 1, name: `c${id}`, is_done: false });
    const view: BoardView = {
      board: { id: 1, name: "B", open_tasks: 3 },
      columns: [
        { column: column(1), cards: [card(10, 1), card(11, 1)] },
        { column: column(2), cards: [card(20, 2)] },
      ],
    };
    const next = applyLayout(view, moveCard(layoutOf(view), 10, 20, false));
    expect(next.columns[0]?.cards.map((c) => c.id)).toEqual([11]);
    expect(next.columns[1]?.cards.map((c) => [c.id, c.column_id])).toEqual([
      [10, 2],
      [20, 2],
    ]);
  });
});
