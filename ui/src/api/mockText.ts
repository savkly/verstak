/**
 * Текстовая часть демонстрационных данных: чекбоксы в markdown, сроки, подстановки в шаблонах.
 * Настоящая логика живёт в Rust (`crates/core`); здесь её упрощённая копия только для браузера и тестов.
 */
import type { CalendarEvent, Due } from "./types";

export interface ParsedItem {
  /** Номер строки с нуля. */
  line: number;
  /** Текст без срока. */
  text: string;
  done: boolean;
  due: Due | null;
}

const CHECKBOX = /^(\s*(?:[-*+]|\d+[.)])\s+\[)([ xX])(\]\s*)(.*)$/;
const ISO_TAIL = /\s@(\d{4}-\d{2}-\d{2}(?: \d{2}:\d{2})?)\s*$/;
const ANY_TAIL = /\s@([^@\s][^@]*?)\s*$/;

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

export function isoDate(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

export function localDateTime(date: Date): string {
  return `${isoDate(date)}T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

export function addDays(date: Date, days: number): Date {
  const next = new Date(date.getFullYear(), date.getMonth(), date.getDate() + days);
  return next;
}

/** Строки markdown вне блоков кода, где может быть чекбокс. */
function* checkboxLines(body: string): Generator<{ line: number; match: RegExpExecArray }> {
  let fence = false;
  const lines = body.split("\n");
  for (const [line, text] of lines.entries()) {
    if (/^\s*(```|~~~)/.test(text)) {
      fence = !fence;
      continue;
    }
    if (fence) continue;
    const match = CHECKBOX.exec(text);
    if (match) yield { line, match };
  }
}

export function parseItems(body: string): ParsedItem[] {
  const items: ParsedItem[] = [];
  for (const { line, match } of checkboxLines(body)) {
    const raw = match[4] ?? "";
    const tail = ISO_TAIL.exec(raw);
    items.push({
      line,
      text: (tail ? raw.slice(0, tail.index) : raw).trim(),
      done: match[2] !== " ",
      due: tail?.[1] ?? null,
    });
  }
  return items;
}

/** Ставит или снимает галочку в строке `line`; остальной текст не меняется. */
export function setDoneInBody(body: string, line: number, done: boolean): string {
  const lines = body.split("\n");
  const text = lines[line];
  if (text === undefined) return body;
  const match = CHECKBOX.exec(text);
  if (!match) return body;
  lines[line] = `${match[1]}${done ? "x" : " "}${match[3]}${match[4]}`;
  return lines.join("\n");
}

function validDate(iso: string): boolean {
  const [y, m, d] = iso.split("-").map(Number);
  if (y === undefined || m === undefined || d === undefined) return false;
  const date = new Date(y, m - 1, d);
  return date.getFullYear() === y && date.getMonth() === m - 1 && date.getDate() === d;
}

const WORD_OFFSETS: Record<string, number> = { вчера: -1, сегодня: 0, завтра: 1, послезавтра: 2 };

/** День недели → номер как у `Date.getDay()`. */
const WEEKDAYS: [RegExp, number][] = [
  [/^(?:в |во )?(?:понедельник|пн)(?=\s|$)/, 1],
  [/^(?:в |во )?(?:вторник|вт)(?=\s|$)/, 2],
  [/^(?:в )?(?:среду|среда|ср)(?=\s|$)/, 3],
  [/^(?:в )?(?:четверг|чт)(?=\s|$)/, 4],
  [/^(?:в )?(?:пятницу|пятница|пт)(?=\s|$)/, 5],
  [/^(?:в )?(?:субботу|суббота|сб)(?=\s|$)/, 6],
  [/^(?:в )?(?:воскресенье|вс)(?=\s|$)/, 0],
];

const MONTHS = ["янв", "фев", "мар", "апр", "ма", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"];

/** Дата без года — ближайшая не прошедшая. */
function nearest(day: number, month: number, now: Date): string | null {
  for (const year of [now.getFullYear(), now.getFullYear() + 1]) {
    const iso = `${year}-${pad(month)}-${pad(day)}`;
    if (validDate(iso) && iso >= isoDate(now)) return iso;
  }
  return null;
}

/** Снимает с начала строки дату: возвращает ISO-день (возможно, неверный) и остаток. */
function takeDay(rest: string, now: Date): { date: string; rest: string } | null {
  const done = (date: string, used: string) => ({
    date,
    rest: rest.slice(used.length).replace(/^[\st]+/, ""),
  });
  const iso = /^(\d{4}-\d{2}-\d{2})(?=[\st]|$)/.exec(rest);
  if (iso?.[1]) return done(iso[1], iso[0]);
  const word = /^(вчера|сегодня|послезавтра|завтра)(?=\s|$)/.exec(rest);
  if (word?.[1]) return done(isoDate(addDays(now, WORD_OFFSETS[word[1]] ?? 0)), word[0]);
  const after = /^через (?:(\d+) )?(недел[юиь]|нед|дн(?:ей|я|ь)|день)(?=\s|$)/.exec(rest);
  if (after) {
    const count = after[1] === undefined ? 1 : Number(after[1]);
    const days = after[2]?.startsWith("н") ? count * 7 : count;
    return done(isoDate(addDays(now, days)), after[0]);
  }
  for (const [pattern, weekday] of WEEKDAYS) {
    const hit = pattern.exec(rest);
    if (hit) {
      // Ближайший будущий день недели: сегодняшний — через неделю.
      const ahead = ((weekday - now.getDay() + 6) % 7) + 1;
      return done(isoDate(addDays(now, ahead)), hit[0]);
    }
  }
  const dotted = /^(\d{1,2})\.(\d{1,2})(?:\.(\d{4}))?(?=\s|$)/.exec(rest);
  if (dotted) {
    const day = Number(dotted[1]);
    const month = Number(dotted[2]);
    const date = dotted[3] ? `${dotted[3]}-${pad(month)}-${pad(day)}` : nearest(day, month, now);
    return date ? done(date, dotted[0]) : null;
  }
  const named = /^(\d{1,2}) ([а-я]+)(?: (\d{4}))?(?=\s|$)/.exec(rest);
  if (named) {
    const month = MONTHS.findIndex((prefix) => named[2]?.startsWith(prefix)) + 1;
    if (month === 0) return null;
    const day = Number(named[1]);
    const date = named[3] ? `${named[3]}-${pad(month)}-${pad(day)}` : nearest(day, month, now);
    return date ? done(date, named[0]) : null;
  }
  return null;
}

/**
 * «завтра 15:00» → `2026-12-26 15:00`; не срок — `null`. Понимает ISO, «вчера/сегодня/завтра»,
 * дни недели, «через 3 дня / неделю», «25.12», «25 декабря» и время («15:00», «в 15»).
 */
export function parseDue(text: string, now: Date): Due | null {
  const input = text.trim().toLowerCase().replace(/\s+/g, " ");
  const head = takeDay(input, now);
  const date = head?.date ?? null;
  const rest = head ? head.rest : input;
  let time: string | null = null;
  if (rest) {
    const full = /^(?:в )?(\d{1,2}):(\d{2})$/.exec(rest);
    const hourOnly = /^в (\d{1,2})$/.exec(rest);
    const hours = Number(full?.[1] ?? hourOnly?.[1]);
    const minutes = Number(full?.[2] ?? 0);
    if ((!full && !hourOnly) || hours > 23 || minutes > 59) return null;
    time = `${pad(hours)}:${pad(minutes)}`;
  }
  if (date === null && time === null) return null;
  if (date !== null && !validDate(date)) return null;
  const day = date ?? isoDate(now);
  return time ? `${day} ${time}` : day;
}

/** Превращает «@завтра 15:00» в конце чекбоксов в формат хранения. */
export function normalizeDues(body: string, now: Date): string {
  const lines = body.split("\n");
  for (const { line, match } of checkboxLines(body)) {
    const raw = match[4] ?? "";
    if (ISO_TAIL.test(raw)) continue;
    const tail = ANY_TAIL.exec(raw);
    const due = tail?.[1] ? parseDue(tail[1], now) : null;
    if (tail && due) {
      lines[line] = `${match[1]}${match[2]}${match[3]}${raw.slice(0, tail.index)} @${due}`;
    }
  }
  return lines.join("\n");
}

export interface TemplateContext {
  now: Date;
  board: string;
  title: string;
  event?: CalendarEvent | undefined;
}

function eventStart(event: CalendarEvent): Date {
  const [datePart = "", timePart = "00:00"] = event.start.split("T");
  const [y = 0, m = 1, d = 1] = datePart.split("-").map(Number);
  const [hh = 0, mm = 0] = timePart.split(":").map(Number);
  return new Date(y, m - 1, d, hh, mm);
}

/** Подстановки `{{дата}}`, `{{дата+3}}`, `{{время}}`, `{{доска}}`, `{{название}}` и поля встречи. */
export function renderTemplate(template: string, context: TemplateContext): string {
  const base = context.event ? eventStart(context.event) : context.now;
  return template.replace(/\{\{([^{}]+)\}\}/g, (whole, inner: string) => {
    const key = inner.toLowerCase().replace(/\s+/g, "");
    const shifted = /^дата\+(\d+)$/.exec(key);
    if (shifted) return isoDate(addDays(base, Number(shifted[1])));
    switch (key) {
      case "дата":
        return isoDate(base);
      case "время":
        return `${pad(base.getHours())}:${pad(base.getMinutes())}`;
      case "доска":
        return context.board;
      case "название":
        return context.title;
      case "место":
        return context.event?.location ?? "";
      case "участники":
        return context.event?.attendees.join(", ") ?? "";
      case "ссылка":
        return context.event?.url ?? "";
      case "описание":
        return context.event?.notes ?? "";
      default:
        return whole;
    }
  });
}

/** Содержимое задачи из встречи, если у доски нет шаблона по умолчанию. */
export function eventBody(event: CalendarEvent): string {
  const start = eventStart(event);
  const lines = [
    `**Когда:** ${isoDate(start)} ${pad(start.getHours())}:${pad(start.getMinutes())}`,
  ];
  if (event.location) lines.push(`**Где:** ${event.location}`);
  if (event.attendees.length > 0) lines.push(`**Участники:** ${event.attendees.join(", ")}`);
  if (event.url) lines.push(`**Ссылка:** ${event.url}`);
  if (event.notes) lines.push("", event.notes);
  return `${lines.join("\n\n")}\n`;
}

/** Порядок сроков: по дню, в пределах дня срок без времени — после сроков со временем. */
export function compareDue(a: Due, b: Due): number {
  const key = (due: Due) => `${due.slice(0, 10)} ${due.length > 10 ? due.slice(11) : "99:99"}`;
  return key(a).localeCompare(key(b));
}
