import { describe, expect, it } from "vitest";
import { type NavState, navReducer, type Route } from "./route";

const board = (boardId: number): Route => ({ name: "board", boardId });
const start: NavState = { route: board(1), history: [] };

describe("navReducer", () => {
  it("помнит пройденные экраны и возвращает назад", () => {
    const s1 = navReducer(start, { type: "go", route: { name: "task", taskId: 5 } });
    const s2 = navReducer(s1, { type: "go", route: { name: "today" } });
    expect(s2.history).toHaveLength(2);
    const s3 = navReducer(s2, { type: "back" });
    expect(s3.route).toEqual({ name: "task", taskId: 5 });
    expect(navReducer(start, { type: "back" })).toBe(start);
  });

  it("не дублирует тот же экран", () => {
    expect(navReducer(start, { type: "go", route: board(1) })).toBe(start);
  });

  it("backTo возвращает на предыдущий экран или подменяет текущий", () => {
    const opened = navReducer(start, { type: "go", route: { name: "task", taskId: 5 } });
    expect(navReducer(opened, { type: "backTo", route: board(1) })).toEqual(start);
    const other = navReducer(opened, { type: "backTo", route: board(2) });
    expect(other.route).toEqual(board(2));
    expect(other.history).toEqual([board(1)]);
  });
});
