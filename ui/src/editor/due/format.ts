/**
 * Срок в тексте и его подпись на чипе. Разбираем только уже записанный срок
 * (`@2026-12-25` или `@2026-12-25 15:00`); человеческие формулировки превращает в ISO
 * `api.parseDue`.
 */
import type { Due } from "../../api";

/** Срок в самом конце текста пункта (пробелы в конце допускаются). */
const TAIL = /(^|\s)@(\d{4})-(\d{2})-(\d{2})(?: (\d{2}):(\d{2}))?(?=\s*$)/;

export interface DueMatch {
  /** Смещение `@` в тексте. */
  start: number;
  /** Смещение за последним символом срока. */
  end: number;
  due: Due;
}

function validDate(y: number, m: number, d: number): boolean {
  const date = new Date(y, m - 1, d);
  return date.getFullYear() === y && date.getMonth() === m - 1 && date.getDate() === d;
}

/** Находит срок в конце текста пункта. Невозможные даты (`@2026-13-45`) сроком не считаются. */
export function matchDueTail(text: string): DueMatch | null {
  const m = TAIL.exec(text);
  if (!m) return null;
  const [, lead = "", y = "", mo = "", d = "", hh, mm] = m;
  if (!validDate(Number(y), Number(mo), Number(d))) return null;
  if (hh !== undefined && mm !== undefined && (Number(hh) > 23 || Number(mm) > 59)) return null;
  const start = m.index + lead.length;
  const due = hh !== undefined ? `${y}-${mo}-${d} ${hh}:${mm}` : `${y}-${mo}-${d}`;
  return { start, end: start + 1 + due.length, due };
}

export interface DueParts {
  date: string;
  time: string | null;
}

export function splitDue(due: Due): DueParts {
  const [date = "", time] = due.split(" ");
  return { date, time: time ?? null };
}

export function joinDue(date: string, time: string | null): Due {
  return time ? `${date} ${time}` : date;
}

export const dueToken = (due: Due): string => `@${due}`;

const MONTHS = ["янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"];

function dayStart(date: Date): number {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

function parseParts(due: Due): { day: Date; hour: number | null; minute: number } {
  const { date, time } = splitDue(due);
  const [y = 0, m = 1, d = 1] = date.split("-").map(Number);
  const [hh, mm] = time ? time.split(":").map(Number) : [];
  return { day: new Date(y, m - 1, d), hour: hh ?? null, minute: mm ?? 0 };
}

/** Подпись чипа: «сегодня, 15:00», «завтра», «25 дек», «25 дек 2027». */
export function dueLabel(due: Due, now: Date): string {
  const { day } = parseParts(due);
  const { time } = splitDue(due);
  const diff = Math.round((dayStart(day) - dayStart(now)) / 86_400_000);
  let name: string;
  if (diff === 0) name = "сегодня";
  else if (diff === 1) name = "завтра";
  else if (diff === -1) name = "вчера";
  else {
    name = `${day.getDate()} ${MONTHS[day.getMonth()]}`;
    if (day.getFullYear() !== now.getFullYear()) name += ` ${day.getFullYear()}`;
  }
  return time ? `${name}, ${time}` : name;
}

/** Срок прошёл: день раньше сегодняшнего, а при заданном времени — момент раньше «сейчас». */
export function isOverdue(due: Due, now: Date): boolean {
  const { day, hour, minute } = parseParts(due);
  if (hour === null) return dayStart(day) < dayStart(now);
  return (
    new Date(day.getFullYear(), day.getMonth(), day.getDate(), hour, minute).getTime() <
    now.getTime()
  );
}

/** Полная подпись для подсказки: «25 декабря 2026, 15:00». */
export function dueFullLabel(due: Due): string {
  const { day } = parseParts(due);
  const { time } = splitDue(due);
  const text = day.toLocaleDateString("ru-RU", { day: "numeric", month: "long", year: "numeric" });
  return time ? `${text}, ${time}` : text;
}

const WEEKDAYS = ["вс", "пн", "вт", "ср", "чт", "пт", "сб"];

/** Дата без «сегодня/завтра» для подсказок: «пн, 22 дек» или «пн, 22 дек, 15:00». */
export function dueDate(due: Due, now: Date): string {
  const { day } = parseParts(due);
  const { time } = splitDue(due);
  let text = `${WEEKDAYS[day.getDay()]}, ${day.getDate()} ${MONTHS[day.getMonth()]}`;
  if (day.getFullYear() !== now.getFullYear()) text += ` ${day.getFullYear()}`;
  return time ? `${text}, ${time}` : text;
}
