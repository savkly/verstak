/**
 * Реализация `Api` в памяти — для `npm run dev` в браузере и для тестов. Повторяет поведение ядра:
 * ревизии и `conflict`, шаблоны и подстановки, чекбоксы и счётчики из markdown.
 */
import type { Api } from "./client";
import { seed } from "./mockSeed";
import {
  addDays,
  compareDue,
  eventBody,
  isoDate,
  localDateTime,
  normalizeDues,
  parseDue,
  parseItems,
  renderTemplate,
  setDoneInBody,
} from "./mockText";
import type {
  Access,
  AgendaItem,
  ApiError,
  ApiErrorKind,
  Board,
  CalendarEvent,
  Column,
  ColumnId,
  NewColumn,
  SyncStatus,
  Task,
  TaskCard,
  TaskId,
  Template,
  TemplateChoice,
} from "./types";

export interface MockOptions {
  /** Текущее время; по умолчанию — настоящее. */
  now?: () => Date;
  /** Доступ к «Календарю». */
  calendar?: Access;
  /** Синхронизация сразу заканчивается ошибкой. */
  syncError?: boolean;
  /** Ни одной доски. */
  empty?: boolean;
}

export interface MockApi extends Api {
  /** Имитирует изменение базы из другого процесса: зовёт подписчиков `onStoreChanged`. */
  emitChange(): void;
}

function fail(kind: ApiErrorKind, message: string): ApiError {
  return { kind, message };
}

function copy<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

const DEFAULT_COLUMNS: NewColumn[] = [
  { name: "Входящие", is_done: false },
  { name: "В работе", is_done: false },
  { name: "Готово", is_done: true },
];

function plain(text: string): string {
  return text
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/[*_`~]/g, "")
    .trim();
}

/** Настройки для ручной проверки в браузере: `?mock=denied,sync-error,empty`. */
export function optionsFromLocation(): MockOptions {
  const flags =
    new URLSearchParams(globalThis.location?.search ?? "").get("mock")?.split(",") ?? [];
  const options: MockOptions = {};
  if (flags.includes("denied")) options.calendar = "denied";
  if (flags.includes("sync-error")) options.syncError = true;
  if (flags.includes("empty")) options.empty = true;
  return options;
}

export function createMockApi(options: MockOptions = optionsFromLocation()): MockApi {
  const clock = options.now ?? (() => new Date());
  const data = seed(clock());
  const noBoards = options.empty === true;
  let boards = noBoards ? [] : data.boards;
  let columns: Column[] = noBoards ? [] : data.columns;
  let tasks: Task[] = noBoards ? [] : data.tasks;
  let templates: Template[] = noBoards ? [] : data.templates;
  const order = new Map<ColumnId, TaskId[]>();
  for (const column of columns) {
    order.set(
      column.id,
      tasks.filter((task) => task.column_id === column.id).map((task) => task.id),
    );
  }
  let nextId = 100;
  const newId = () => ++nextId;
  let calendarAccess: Access = options.calendar ?? "not_determined";
  let status: SyncStatus = {
    reminders: "not_determined",
    calendar: calendarAccess,
    enabled: false,
    last_sync: null,
    last_error: null,
  };
  const listeners = new Set<() => void>();

  const findTask = (id: TaskId): Task => {
    const task = tasks.find((candidate) => candidate.id === id);
    if (!task) throw fail("not_found", `Задача ${id} не найдена.`);
    return task;
  };
  const findColumn = (id: ColumnId): Column => {
    const column = columns.find((candidate) => candidate.id === id);
    if (!column) throw fail("not_found", `Колонка ${id} не найдена.`);
    return column;
  };
  const findBoard = (id: number) => {
    const board = boards.find((candidate) => candidate.id === id);
    if (!board) throw fail("not_found", `Доска ${id} не найдена.`);
    return board;
  };
  const requireName = (name: string, what: string): string => {
    const trimmed = name.trim();
    if (!trimmed) throw fail("invalid", `Название ${what} не может быть пустым.`);
    return trimmed;
  };
  const touch = (task: Task) => {
    task.revision += 1;
    task.updated_at = localDateTime(clock());
  };

  const boardInfo = (id: number): Board => {
    const board = findBoard(id);
    const open = columns
      .filter((column) => column.board_id === id && !column.is_done)
      .reduce((sum, column) => sum + (order.get(column.id)?.length ?? 0), 0);
    return { id, name: board.name, open_tasks: open };
  };

  const cardOf = (task: Task): TaskCard => {
    const items = parseItems(task.body);
    const dues = items.flatMap((item) => (!item.done && item.due ? [item.due] : []));
    return {
      id: task.id,
      column_id: task.column_id,
      title: task.title,
      items_total: items.length,
      items_done: items.filter((item) => item.done).length,
      next_due: dues.sort(compareDue)[0] ?? null,
      from_event: task.event_key !== null,
    };
  };

  const insertAt = (columnId: ColumnId, taskId: TaskId, index: number) => {
    const ids = [...(order.get(columnId) ?? [])];
    ids.splice(Math.max(0, Math.min(index, ids.length)), 0, taskId);
    order.set(columnId, ids);
  };
  const removeFromOrder = (task: Task) => {
    order.set(
      task.column_id,
      (order.get(task.column_id) ?? []).filter((id) => id !== task.id),
    );
  };

  const resolveBody = (
    column: Column,
    title: string,
    choice: TemplateChoice,
    event?: CalendarEvent,
  ): string => {
    const own = templates.filter((template) => template.board_id === column.board_id);
    const chosen =
      choice.kind === "template"
        ? own.find((template) => template.id === choice.id)
        : choice.kind === "default"
          ? own.find((template) => template.is_default)
          : undefined;
    if (choice.kind === "template" && !chosen) throw fail("not_found", "Шаблон не найден.");
    if (!chosen) return event && choice.kind === "default" ? eventBody(event) : "";
    return renderTemplate(chosen.body, {
      now: clock(),
      board: findBoard(column.board_id).name,
      title,
      event,
    });
  };

  const addTask = (column: Column, title: string, body: string, eventKey: string | null) => {
    const now = localDateTime(clock());
    const task: Task = {
      id: newId(),
      board_id: column.board_id,
      column_id: column.id,
      title,
      body: normalizeDues(body, clock()),
      revision: 1,
      event_key: eventKey,
      created_at: now,
      updated_at: now,
    };
    tasks = [...tasks, task];
    insertAt(column.id, task.id, Number.MAX_SAFE_INTEGER);
    return task;
  };

  const requireCalendar = () => {
    if (calendarAccess === "not_determined") {
      calendarAccess = "granted";
      status = { ...status, calendar: "granted" };
    }
    if (calendarAccess === "denied") {
      throw fail(
        "access",
        "Нет доступа к «Календарю». Разрешите его в Системных настройках → Конфиденциальность и безопасность → Календари.",
      );
    }
  };

  /** Выполняет операцию, отдаёт копию результата и отклоняется значением `ApiError`. */
  const run = <T>(operation: () => T): Promise<T> =>
    new Promise((resolve, reject) => {
      try {
        const result = operation();
        resolve(result === undefined ? result : copy(result));
      } catch (error) {
        reject(error);
      }
    });

  const api: MockApi = {
    boards: () => run(() => boards.map((board) => boardInfo(board.id))),
    createBoard: (name, newColumns) =>
      run(() => {
        const id = newId();
        boards = [...boards, { id, name: requireName(name, "доски") }];
        for (const spec of newColumns.length > 0 ? newColumns : DEFAULT_COLUMNS) {
          const column = {
            id: newId(),
            board_id: id,
            name: requireName(spec.name, "колонки"),
            is_done: spec.is_done,
          };
          columns = [...columns, column];
          order.set(column.id, []);
        }
        return boardInfo(id);
      }),
    renameBoard: (id, name) =>
      run(() => {
        const board = findBoard(id);
        board.name = requireName(name, "доски");
        return boardInfo(id);
      }),
    deleteBoard: (id) =>
      run(() => {
        findBoard(id);
        for (const column of columns.filter((candidate) => candidate.board_id === id)) {
          order.delete(column.id);
        }
        boards = boards.filter((board) => board.id !== id);
        columns = columns.filter((column) => column.board_id !== id);
        tasks = tasks.filter((task) => task.board_id !== id);
        templates = templates.filter((template) => template.board_id !== id);
      }),
    boardView: (id) =>
      run(() => ({
        board: boardInfo(id),
        columns: columns
          .filter((column) => column.board_id === id)
          .map((column) => ({
            column,
            cards: (order.get(column.id) ?? []).map((taskId) => cardOf(findTask(taskId))),
          })),
      })),

    createColumn: (boardId, spec) =>
      run(() => {
        findBoard(boardId);
        const column = {
          id: newId(),
          board_id: boardId,
          name: requireName(spec.name, "колонки"),
          is_done: spec.is_done,
        };
        columns = [...columns, column];
        order.set(column.id, []);
        return column;
      }),
    updateColumn: (id, patch) =>
      run(() => {
        const column = findColumn(id);
        if (patch.name !== undefined) column.name = requireName(patch.name, "колонки");
        if (patch.is_done !== undefined) column.is_done = patch.is_done;
        return column;
      }),
    moveColumn: (id, index) =>
      run(() => {
        const column = findColumn(id);
        const siblings = columns.filter((candidate) => candidate.board_id === column.board_id);
        const rest = siblings.filter((candidate) => candidate.id !== id);
        rest.splice(Math.max(0, Math.min(index, rest.length)), 0, column);
        columns = [
          ...columns.filter((candidate) => candidate.board_id !== column.board_id),
          ...rest,
        ];
      }),
    deleteColumn: (id) =>
      run(() => {
        const column = findColumn(id);
        if ((order.get(id)?.length ?? 0) > 0) {
          throw fail(
            "invalid",
            "В колонке есть задачи. Перенесите или удалите их, потом удалите колонку.",
          );
        }
        if (columns.filter((candidate) => candidate.board_id === column.board_id).length === 1) {
          throw fail("invalid", "Нельзя удалить последнюю колонку доски.");
        }
        columns = columns.filter((candidate) => candidate.id !== id);
        order.delete(id);
      }),

    createTask: (columnId, title, choice) =>
      run(() => {
        const column = findColumn(columnId);
        const trimmed = requireName(title, "задачи");
        return addTask(column, trimmed, resolveBody(column, trimmed, choice), null);
      }),
    task: (id) => run(() => findTask(id)),
    updateTask: (id, patch, baseRevision) =>
      run(() => {
        const task = findTask(id);
        if (task.revision !== baseRevision) {
          throw fail("conflict", "Задача изменилась в другом месте — обновите её и повторите.");
        }
        const title = patch.title === undefined ? task.title : requireName(patch.title, "задачи");
        const body = patch.body === undefined ? task.body : normalizeDues(patch.body, clock());
        if (title !== task.title || body !== task.body) {
          task.title = title;
          task.body = body;
          touch(task);
        }
        return task;
      }),
    moveTask: (id, columnId, index) =>
      run(() => {
        const task = findTask(id);
        const column = findColumn(columnId);
        if (column.board_id !== task.board_id) {
          throw fail("invalid", "Задачу нельзя перенести на другую доску.");
        }
        removeFromOrder(task);
        task.column_id = columnId;
        insertAt(columnId, id, index);
      }),
    deleteTask: (id) =>
      run(() => {
        const task = findTask(id);
        removeFromOrder(task);
        tasks = tasks.filter((candidate) => candidate.id !== id);
      }),
    search: (query) =>
      run(() => {
        const needle = query.trim().toLowerCase();
        if (!needle) return [];
        return tasks
          .filter(
            (task) =>
              task.title.toLowerCase().includes(needle) || task.body.toLowerCase().includes(needle),
          )
          .slice(0, 20)
          .map((task) => ({
            task_id: task.id,
            title: task.title,
            board_name: findBoard(task.board_id).name,
            column_name: findColumn(task.column_id).name,
          }));
      }),

    setItemDone: (id, done) =>
      run(() => {
        const task = findTask(Math.floor(id / 1000));
        const item = parseItems(task.body)[id % 1000];
        if (!item) throw fail("not_found", `Пункт ${id} не найден.`);
        const body = setDoneInBody(task.body, item.line, done);
        if (body !== task.body) {
          task.body = body;
          touch(task);
        }
        return task;
      }),
    agenda: (days) =>
      run(() => {
        const until = isoDate(addDays(clock(), days));
        const result: AgendaItem[] = [];
        for (const task of tasks) {
          if (findColumn(task.column_id).is_done) continue;
          for (const [index, item] of parseItems(task.body).entries()) {
            if (item.done || !item.due || item.due.slice(0, 10) > until) continue;
            result.push({
              item_id: task.id * 1000 + index,
              task_id: task.id,
              task_title: task.title,
              board_id: task.board_id,
              board_name: findBoard(task.board_id).name,
              text: plain(item.text),
              due: item.due,
            });
          }
        }
        return result.sort((a, b) => compareDue(a.due, b.due));
      }),
    parseDue: (text) => run(() => parseDue(text, clock())),

    templates: (boardId) =>
      run(() => templates.filter((template) => template.board_id === boardId)),
    createTemplate: (spec) =>
      run(() => {
        findBoard(spec.board_id);
        const template = { ...spec, id: newId(), name: requireName(spec.name, "шаблона") };
        if (template.is_default) {
          for (const other of templates) {
            if (other.board_id === spec.board_id) other.is_default = false;
          }
        }
        templates = [...templates, template];
        return template;
      }),
    updateTemplate: (id, patch) =>
      run(() => {
        const template = templates.find((candidate) => candidate.id === id);
        if (!template) throw fail("not_found", `Шаблон ${id} не найден.`);
        if (patch.name !== undefined) template.name = requireName(patch.name, "шаблона");
        if (patch.body !== undefined) template.body = patch.body;
        if (patch.is_default !== undefined) {
          if (patch.is_default) {
            for (const other of templates) {
              if (other.board_id === template.board_id) other.is_default = false;
            }
          }
          template.is_default = patch.is_default;
        }
        return template;
      }),
    deleteTemplate: (id) =>
      run(() => {
        if (!templates.some((template) => template.id === id)) {
          throw fail("not_found", `Шаблон ${id} не найден.`);
        }
        templates = templates.filter((template) => template.id !== id);
      }),

    events: (days) =>
      run(() => {
        requireCalendar();
        const from = isoDate(clock());
        const until = isoDate(addDays(clock(), days - 1));
        const linked = new Map(
          tasks.flatMap((task) => (task.event_key ? [[task.event_key, task.id] as const] : [])),
        );
        return data.events
          .filter((event) => event.start.slice(0, 10) >= from && event.start.slice(0, 10) <= until)
          .sort((a, b) => a.start.localeCompare(b.start))
          .map((event) => ({ event, task_id: linked.get(event.key) ?? null }));
      }),
    createTaskFromEvent: (columnId, event, choice) =>
      run(() => {
        const column = findColumn(columnId);
        if (tasks.some((task) => task.event_key === event.key)) {
          throw fail("invalid", "Задача из этой встречи уже создана.");
        }
        return addTask(
          column,
          event.title,
          resolveBody(column, event.title, choice, event),
          event.key,
        );
      }),

    syncStatus: () => run(() => status),
    setSyncEnabled: (enabled) =>
      run(() => {
        status = enabled
          ? {
              ...status,
              reminders: "granted",
              enabled: true,
              last_sync: options.syncError ? null : localDateTime(clock()),
              last_error: options.syncError
                ? "Не удалось связаться с «Напоминаниями». Проверьте доступ в Системных настройках."
                : null,
            }
          : { ...status, enabled: false, last_error: null };
        return status;
      }),
    syncNow: () =>
      run(() => {
        if (!status.enabled) throw fail("invalid", "Синхронизация выключена.");
        if (options.syncError)
          throw fail("external", status.last_error ?? "Синхронизация не удалась.");
        status = { ...status, last_sync: localDateTime(clock()), last_error: null };
        return { created: 0, pushed: 0, pulled: 0, deleted: 0, unlinked: 0, skipped: false };
      }),

    openExternal: (url) =>
      run(() => {
        window.open(url, "_blank", "noopener,noreferrer");
      }),
    // Вкладку браузера закрывают без спроса; в приложении этим занят `tauri.ts`.
    onCloseRequested: () => () => {},

    onStoreChanged: (handler) => {
      listeners.add(handler);
      return () => {
        listeners.delete(handler);
      };
    },
    emitChange: () => {
      for (const handler of [...listeners]) handler();
    },
  };
  return api;
}
