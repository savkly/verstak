/** Типы домена. Повторяют `crates/core/src/model.rs` — меняйте вместе. */

export type BoardId = number;
export type ColumnId = number;
export type TaskId = number;
export type ItemId = number;
export type TemplateId = number;

/** Срок: `2026-12-25` или `2026-12-25 15:00`. */
export type Due = string;
/** Местное время без пояса: `2026-12-25T15:00:00`. */
export type LocalDateTime = string;

export interface Board {
  id: BoardId;
  name: string;
  open_tasks: number;
}

export interface Column {
  id: ColumnId;
  board_id: BoardId;
  name: string;
  is_done: boolean;
}

export interface NewColumn {
  name: string;
  is_done: boolean;
}

export interface ColumnPatch {
  name?: string;
  is_done?: boolean;
}

export interface Task {
  id: TaskId;
  board_id: BoardId;
  column_id: ColumnId;
  title: string;
  body: string;
  revision: number;
  event_key: string | null;
  created_at: LocalDateTime;
  updated_at: LocalDateTime;
}

export interface TaskPatch {
  title?: string;
  body?: string;
}

export interface TaskCard {
  id: TaskId;
  column_id: ColumnId;
  title: string;
  items_total: number;
  items_done: number;
  next_due: Due | null;
  from_event: boolean;
}

export interface ColumnView {
  column: Column;
  cards: TaskCard[];
}

export interface BoardView {
  board: Board;
  columns: ColumnView[];
}

export interface AgendaItem {
  item_id: ItemId;
  task_id: TaskId;
  task_title: string;
  board_id: BoardId;
  board_name: string;
  text: string;
  due: Due;
}

export interface SearchHit {
  task_id: TaskId;
  title: string;
  board_name: string;
  column_name: string;
}

export interface Template {
  id: TemplateId;
  board_id: BoardId;
  name: string;
  body: string;
  is_default: boolean;
}

export interface NewTemplate {
  board_id: BoardId;
  name: string;
  body: string;
  is_default: boolean;
}

export interface TemplatePatch {
  name?: string;
  body?: string;
  is_default?: boolean;
}

export type TemplateChoice =
  { kind: "default" } | { kind: "empty" } | { kind: "template"; id: TemplateId };

export interface CalendarEvent {
  key: string;
  title: string;
  start: LocalDateTime;
  end: LocalDateTime;
  all_day: boolean;
  location: string | null;
  url: string | null;
  notes: string | null;
  attendees: string[];
  calendar: string;
}

/** Встреча и задача, которая из неё уже создана. */
export interface EventEntry {
  event: CalendarEvent;
  task_id: TaskId | null;
}

export type Access = "not_determined" | "denied" | "granted";

export interface SyncReport {
  created: number;
  pushed: number;
  pulled: number;
  deleted: number;
  unlinked: number;
  /** Не выполнялась: её уже ведёт другой процесс. */
  skipped: boolean;
}

export interface SyncStatus {
  reminders: Access;
  calendar: Access;
  /** Включена ли фоновая синхронизация с «Напоминаниями». */
  enabled: boolean;
  /** Последняя успешная синхронизация. */
  last_sync: LocalDateTime | null;
  /** Ошибка последней попытки. */
  last_error: string | null;
}

export type ApiErrorKind =
  "not_found" | "conflict" | "invalid" | "access" | "external" | "internal";

/** То, чем отклоняется промис любого вызова `Api`. */
export interface ApiError {
  kind: ApiErrorKind;
  message: string;
}
