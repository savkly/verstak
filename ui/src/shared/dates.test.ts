import { describe, expect, it } from "vitest";
import { formatDayHeading, formatDue, formatSynced, isOverdue, plural } from "./dates";

const NOW = new Date(2026, 11, 21, 12, 0);

describe("formatDue", () => {
  it("называет сегодня, завтра и дальше по дате", () => {
    expect(formatDue("2026-12-21 15:00", NOW)).toBe("сегодня, 15:00");
    expect(formatDue("2026-12-21", NOW)).toBe("сегодня");
    expect(formatDue("2026-12-22", NOW)).toBe("завтра");
    expect(formatDue("2026-12-22 09:30", NOW)).toBe("завтра, 09:30");
    expect(formatDue("2026-12-25", NOW)).toBe("25 дек");
    expect(formatDue("2026-12-25 15:00", NOW)).toBe("25 дек, 15:00");
  });

  it("помечает просроченное", () => {
    expect(formatDue("2026-12-20", NOW)).toBe("просрочено: 20 дек");
    expect(formatDue("2026-12-01 10:00", NOW)).toBe("просрочено: 1 дек");
    expect(isOverdue("2026-12-20", NOW)).toBe(true);
    expect(isOverdue("2026-12-21", NOW)).toBe(false);
  });

  it("добавляет год, если он не текущий, и переходит через границу года", () => {
    expect(formatDue("2027-01-05", NOW)).toBe("5 янв 2027");
    expect(formatDue("2026-12-31", new Date(2026, 11, 30))).toBe("завтра");
    expect(formatDue("2027-01-01", new Date(2026, 11, 31))).toBe("завтра");
  });
});

describe("formatDayHeading", () => {
  it("подписывает день недели", () => {
    expect(formatDayHeading("2026-12-21", NOW)).toBe("Сегодня, 21 декабря");
    expect(formatDayHeading("2026-12-22T10:00:00", NOW)).toBe("Завтра, 22 декабря");
    expect(formatDayHeading("2026-12-23", NOW)).toBe("Среда, 23 декабря");
  });
});

describe("formatSynced", () => {
  it("пишет относительное время", () => {
    expect(formatSynced("2026-12-21T12:00:00", NOW)).toBe("только что");
    expect(formatSynced("2026-12-21T11:55:00", NOW)).toBe("5 мин назад");
    expect(formatSynced("2026-12-21T08:05:00", NOW)).toBe("сегодня в 08:05");
    expect(formatSynced("2026-12-20T09:10:00", NOW)).toBe("вчера в 09:10");
    expect(formatSynced("2026-12-10T18:00:00", NOW)).toBe("10 дек в 18:00");
  });
});

describe("plural", () => {
  it("склоняет", () => {
    expect([1, 2, 5, 11, 21, 112].map((n) => plural(n, "задача", "задачи", "задач"))).toEqual([
      "задача",
      "задачи",
      "задач",
      "задач",
      "задача",
      "задач",
    ]);
  });
});
