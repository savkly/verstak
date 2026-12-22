import type {
  AgendaItem,
  Board,
  BoardId,
  BoardView,
  CalendarEvent,
  Column,
  ColumnId,
  ColumnPatch,
  Due,
  EventEntry,
  ItemId,
  NewColumn,
  NewTemplate,
  SearchHit,
  SyncReport,
  SyncStatus,
  Task,
  TaskId,
  TaskPatch,
  Template,
  TemplateChoice,
  TemplateId,
  TemplatePatch,
} from "./types";

/**
 * Единственная дверь интерфейса к данным. Реализации: `tauri.ts` (приложение) и `mock.ts`
 * (браузер и тесты).
 *
 * В Tauri метод `boardView` — команда `board_view`, имена аргументов совпадают с указанными здесь.
 * Любой вызов отклоняется значением `ApiError`.
 */
export interface Api {
  boards(): Promise<Board[]>;
  /** Пустой `columns` — стандартные колонки. */
  createBoard(name: string, columns: NewColumn[]): Promise<Board>;
  renameBoard(id: BoardId, name: string): Promise<Board>;
  deleteBoard(id: BoardId): Promise<void>;
  boardView(id: BoardId): Promise<BoardView>;

  createColumn(boardId: BoardId, column: NewColumn): Promise<Column>;
  updateColumn(id: ColumnId, patch: ColumnPatch): Promise<Column>;
  moveColumn(id: ColumnId, index: number): Promise<void>;
  deleteColumn(id: ColumnId): Promise<void>;

  createTask(columnId: ColumnId, title: string, template: TemplateChoice): Promise<Task>;
  task(id: TaskId): Promise<Task>;
  /** Устаревшая `baseRevision` — ошибка `conflict`. */
  updateTask(id: TaskId, patch: TaskPatch, baseRevision: number): Promise<Task>;
  moveTask(id: TaskId, columnId: ColumnId, index: number): Promise<void>;
  deleteTask(id: TaskId): Promise<void>;
  search(query: string): Promise<SearchHit[]>;

  setItemDone(id: ItemId, done: boolean): Promise<Task>;
  /** Просроченное и всё до `days` дней вперёд; 0 — только по сегодня. */
  agenda(days: number): Promise<AgendaItem[]>;
  /** «завтра 15:00» → `2026-12-26 15:00`; не срок — `null`. */
  parseDue(text: string): Promise<Due | null>;

  templates(boardId: BoardId): Promise<Template[]>;
  createTemplate(template: NewTemplate): Promise<Template>;
  updateTemplate(id: TemplateId, patch: TemplatePatch): Promise<Template>;
  deleteTemplate(id: TemplateId): Promise<void>;

  /** Встречи на `days` дней, начиная с сегодня. При необходимости запрашивает доступ. */
  events(days: number): Promise<EventEntry[]>;
  createTaskFromEvent(
    columnId: ColumnId,
    event: CalendarEvent,
    template: TemplateChoice,
  ): Promise<Task>;

  syncStatus(): Promise<SyncStatus>;
  /** Включение запрашивает доступ и сразу синхронизирует. */
  setSyncEnabled(enabled: boolean): Promise<SyncStatus>;
  syncNow(): Promise<SyncReport>;

  /** Открывает ссылку системным приложением. Только `http`, `https`, `mailto`, `tel`. */
  openExternal(url: string): Promise<void>;

  /** Данные изменились, в том числе из этого же окна. Возвращает функцию отписки. */
  onStoreChanged(handler: () => void): () => void;
  /**
   * Окно закрывают или приложение завершают. Окно ждёт ответа: `true` — можно закрывать,
   * `false` — остаться. Возвращает функцию отписки.
   */
  onCloseRequested(handler: () => Promise<boolean>): () => void;
}
