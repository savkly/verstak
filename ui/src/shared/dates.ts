/** Человеческие подписи сроков и дат. Время всегда приходит параметром — функции чистые. */
import type { Due, LocalDateTime } from "../api";

const MONTHS_SHORT = [
  "янв",
  "фев",
  "мар",
  "апр",
  "мая",
  "июн",
  "июл",
  "авг",
  "сен",
  "окт",
  "ноя",
  "дек",
];
const MONTHS_GEN = [
  "января",
  "февраля",
  "марта",
  "апреля",
  "мая",
  "июня",
  "июля",
  "августа",
  "сентября",
  "октября",
  "ноября",
  "декабря",
];
const WEEKDAYS = [
  "воскресенье",
  "понедельник",
  "вторник",
  "среда",
  "четверг",
  "пятница",
  "суббота",
];

export interface DueParts {
  year: number;
  month: number;
  day: number;
  /** `15:00` или `null`. */
  time: string | null;
}

/** Разбирает `2026-12-25` и `2026-12-25 15:00`, а также `2026-12-25T15:00:00`. */
export function parseDueParts(due: Due | LocalDateTime): DueParts {
  const [y = "0", m = "1", d = "1"] = due.slice(0, 10).split("-");
  const time = due.length >= 16 ? due.slice(11, 16) : null;
  return { year: Number(y), month: Number(m), day: Number(d), time };
}

function dayNumber(parts: { year: number; month: number; day: number }): number {
  return Math.round(Date.UTC(parts.year, parts.month - 1, parts.day) / 86_400_000);
}

function today(now: Date) {
  return { year: now.getFullYear(), month: now.getMonth() + 1, day: now.getDate() };
}

/** Разница в днях: 0 — сегодня, 1 — завтра, −1 — вчера. */
export function daysFromToday(due: Due | LocalDateTime, now: Date): number {
  return dayNumber(parseDueParts(due)) - dayNumber(today(now));
}

/** Просрочен ли срок: день уже прошёл. */
export function isOverdue(due: Due, now: Date): boolean {
  return daysFromToday(due, now) < 0;
}

function shortDate(parts: DueParts, now: Date): string {
  const base = `${parts.day} ${MONTHS_SHORT[parts.month - 1] ?? ""}`;
  return parts.year === now.getFullYear() ? base : `${base} ${parts.year}`;
}

/** «сегодня, 15:00», «завтра», «25 дек», «просрочено: 20 дек». */
export function formatDue(due: Due, now: Date): string {
  const parts = parseDueParts(due);
  const delta = daysFromToday(due, now);
  const time = parts.time ? `, ${parts.time}` : "";
  if (delta < 0) return `просрочено: ${shortDate(parts, now)}`;
  if (delta === 0) return `сегодня${time}`;
  if (delta === 1) return `завтра${time}`;
  return `${shortDate(parts, now)}${time}`;
}

/** Заголовок дня в списке: «Сегодня, 21 декабря», «Завтра, 22 декабря», «Среда, 23 декабря». */
export function formatDayHeading(day: Due | LocalDateTime, now: Date): string {
  const parts = parseDueParts(day);
  const date = `${parts.day} ${MONTHS_GEN[parts.month - 1] ?? ""}`;
  const delta = daysFromToday(day, now);
  if (delta === 0) return `Сегодня, ${date}`;
  if (delta === 1) return `Завтра, ${date}`;
  const weekday = WEEKDAYS[new Date(parts.year, parts.month - 1, parts.day).getDay()] ?? "";
  return `${weekday.charAt(0).toUpperCase()}${weekday.slice(1)}, ${date}`;
}

/** `2026-12-21` — сегодняшний день по местному времени. */
export function todayIso(now: Date): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** «понедельник, 21 декабря». */
export function formatLongDate(now: Date): string {
  return `${WEEKDAYS[now.getDay()] ?? ""}, ${now.getDate()} ${MONTHS_GEN[now.getMonth()] ?? ""}`;
}

/** `10:00–10:30` или «весь день». */
export function formatEventTime(start: LocalDateTime, end: LocalDateTime, allDay: boolean): string {
  if (allDay) return "весь день";
  return `${start.slice(11, 16)}–${end.slice(11, 16)}`;
}

/** «только что», «5 мин назад», «сегодня в 14:05», «вчера в 09:10», «20 дек в 18:00». */
export function formatSynced(last: LocalDateTime, now: Date): string {
  const parts = parseDueParts(last);
  const then = new Date(parts.year, parts.month - 1, parts.day, ...timeParts(parts.time));
  const minutes = Math.floor((now.getTime() - then.getTime()) / 60_000);
  if (minutes < 1) return "только что";
  if (minutes < 60) return `${minutes} мин назад`;
  const delta = daysFromToday(last, now);
  if (delta === 0) return `сегодня в ${parts.time}`;
  if (delta === -1) return `вчера в ${parts.time}`;
  return `${shortDate(parts, now)} в ${parts.time}`;
}

function timeParts(time: string | null): [number, number] {
  const [h = "0", m = "0"] = (time ?? "00:00").split(":");
  return [Number(h), Number(m)];
}

/** Склонение: `plural(2, "задача", "задачи", "задач")`. */
export function plural(n: number, one: string, few: string, many: string): string {
  const mod100 = Math.abs(n) % 100;
  const mod10 = mod100 % 10;
  if (mod100 > 10 && mod100 < 20) return many;
  if (mod10 === 1) return one;
  if (mod10 >= 2 && mod10 <= 4) return few;
  return many;
}
