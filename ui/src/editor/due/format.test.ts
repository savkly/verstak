import { describe, expect, it } from "vitest";
import { dueLabel, isOverdue, joinDue, matchDueTail, splitDue } from "./format";

const now = new Date(2026, 11, 21, 12, 0);

describe("matchDueTail", () => {
  it("находит срок с временем и без", () => {
    expect(matchDueTail("Позвонить @2026-12-25 15:00")).toEqual({
      start: 10,
      end: 27,
      due: "2026-12-25 15:00",
    });
    expect(matchDueTail("Позвонить @2026-12-25")?.due).toBe("2026-12-25");
    expect(matchDueTail("@2026-12-25")?.start).toBe(0);
  });
  it("допускает пробелы в конце", () => {
    expect(matchDueTail("a @2026-12-25  ")?.due).toBe("2026-12-25");
  });
  it("срок не в конце или слитно со словом — не срок", () => {
    expect(matchDueTail("a @2026-12-25 потом")).toBeNull();
    expect(matchDueTail("почта@2026-12-25")).toBeNull();
    expect(matchDueTail("a @2026-12-25 15:00x")).toBeNull();
  });
  it("невозможные дата и время — не срок", () => {
    expect(matchDueTail("a @2026-13-01")).toBeNull();
    expect(matchDueTail("a @2026-02-30")).toBeNull();
    expect(matchDueTail("a @2026-12-25 25:00")).toBeNull();
  });
});

describe("dueLabel", () => {
  it("относительные дни", () => {
    expect(dueLabel("2026-12-21", now)).toBe("сегодня");
    expect(dueLabel("2026-12-22 15:00", now)).toBe("завтра, 15:00");
    expect(dueLabel("2026-12-20", now)).toBe("вчера");
  });
  it("дальние даты", () => {
    expect(dueLabel("2026-12-25", now)).toBe("25 дек");
    expect(dueLabel("2027-01-05 09:30", now)).toBe("5 янв 2027, 09:30");
  });
});

describe("isOverdue", () => {
  it("день без времени просрочен только после конца дня", () => {
    expect(isOverdue("2026-12-21", now)).toBe(false);
    expect(isOverdue("2026-12-20", now)).toBe(true);
  });
  it("со временем — по моменту", () => {
    expect(isOverdue("2026-12-21 11:59", now)).toBe(true);
    expect(isOverdue("2026-12-21 12:01", now)).toBe(false);
  });
});

describe("splitDue/joinDue", () => {
  it("обратимы", () => {
    expect(splitDue("2026-12-25 15:00")).toEqual({ date: "2026-12-25", time: "15:00" });
    expect(joinDue("2026-12-25", null)).toBe("2026-12-25");
    expect(joinDue("2026-12-25", "15:00")).toBe("2026-12-25 15:00");
  });
});
