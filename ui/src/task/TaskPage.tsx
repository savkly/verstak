import { useCallback, useEffect, useRef, useState } from "react";
import { api, type BoardId, type Task, type TaskId, toApiError } from "../api";
import { MarkdownEditor } from "../editor/MarkdownEditor";
import { useDialogs } from "../shared/dialogs";
import { Icon } from "../shared/icons";
import { MenuButton, type MenuEntry } from "../shared/Menu";
import { EmptyState, ErrorState, LoadingState } from "../shared/states";
import { useToasts } from "../shared/toasts";
import { useLive } from "../shared/useLive";
import { Autosave, type AutosaveState } from "./autosave";
import { SaveStatus } from "./SaveStatus";
import "./task.css";

export interface TaskPageProps {
  taskId: TaskId;
  /** Вернуться на доску; несохранённое уже отправлено. */
  onBack: (boardId: BoardId | null) => void;
}

/** Правки, которые не удалось записать после ухода со страницы: покажем их при следующем открытии. */
const abandonedDrafts = new Map<
  TaskId,
  { draft: { title?: string; body?: string }; revision: number }
>();

type Load =
  | { kind: "loading" }
  | { kind: "error"; error: unknown }
  | { kind: "gone" }
  | { kind: "ready"; task: Task };

/** Страница задачи: заголовок и редактор на всю область. */
export function TaskPage({ taskId, onBack }: TaskPageProps) {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [attempt, setAttempt] = useState(0);
  // `attempt` запускает повторную загрузку по кнопке «Повторить».
  // biome-ignore lint/correctness/useExhaustiveDependencies: см. выше
  useEffect(() => {
    let stale = false;
    setLoad({ kind: "loading" });
    api.task(taskId).then(
      (task) => {
        if (!stale) setLoad({ kind: "ready", task });
      },
      (error: unknown) => {
        if (stale) return;
        setLoad(
          toApiError(error).kind === "not_found" ? { kind: "gone" } : { kind: "error", error },
        );
      },
    );
    return () => {
      stale = true;
    };
  }, [taskId, attempt]);

  if (load.kind === "ready") return <TaskEditor initial={load.task} onBack={onBack} />;
  return (
    <section className="task-page" aria-label="Задача">
      <header className="task-bar">
        <button type="button" className="btn btn-quiet" onClick={() => onBack(null)}>
          <Icon name="left" /> Назад
        </button>
      </header>
      {load.kind === "loading" && <LoadingState />}
      {load.kind === "error" && (
        <ErrorState
          error={load.error}
          title="Не удалось открыть задачу"
          onRetry={() => setAttempt((n) => n + 1)}
        />
      )}
      {load.kind === "gone" && <EmptyState title="Задача удалена" hint="Её уже нет на доске." />}
    </section>
  );
}

interface EditorProps {
  initial: Task;
  onBack: (boardId: BoardId | null) => void;
}

function TaskEditor({ initial, onBack }: EditorProps) {
  const toasts = useToasts();
  const dialogs = useDialogs();
  const [task, setTask] = useState(initial);
  const stash = abandonedDrafts.get(initial.id);
  const [title, setTitle] = useState(stash?.draft.title ?? initial.title);
  const [body, setBody] = useState(stash?.draft.body ?? initial.body);
  // Последнее название, которое точно записано: к нему возвращается пустое поле.
  const savedTitle = useRef(initial.title);
  // Меняется, когда документ нужно загрузить заново (чужая правка).
  const [generation, setGeneration] = useState(0);
  const [state, setState] = useState<AutosaveState>({
    status: "saved",
    revision: initial.revision,
    error: null,
    pending: null,
  });
  const [incoming, setIncoming] = useState<Task | null>(null);
  const [gone, setGone] = useState(false);
  const scroll = useRef<HTMLDivElement>(null);
  const editorBox = useRef<HTMLDivElement>(null);
  const titleInput = useRef<HTMLInputElement>(null);
  const savedScroll = useRef<{ top: number; height: number } | null>(null);
  const recheck = useRef(false);
  const toastsRef = useRef(toasts);
  toastsRef.current = toasts;

  const [autosave] = useState(
    () =>
      new Autosave<{ title?: string; body?: string }>(
        {
          save: async (draft, base) => {
            try {
              const saved = await api.updateTask(initial.id, draft, base);
              return { kind: "saved", revision: saved.revision };
            } catch (error) {
              const kind = toApiError(error).kind;
              if (kind === "conflict") return { kind: "conflict" };
              if (kind === "not_found") return { kind: "gone" };
              throw error;
            }
          },
          onChange: setState,
          onSaved: (draft) => {
            if (draft.title !== undefined) savedTitle.current = draft.title;
          },
          onAbandoned: (draft, error, revision) => {
            const previous = abandonedDrafts.get(initial.id);
            abandonedDrafts.set(initial.id, {
              draft: { ...previous?.draft, ...draft },
              revision: previous?.revision ?? revision,
            });
            const text = draft.body ?? draft.title ?? "";
            toastsRef.current.show(
              `Не удалось сохранить задачу «${initial.title}»: ${toApiError(error).message} Текст не потерян, он откроется снова вместе с задачей.`,
              {
                label: "Скопировать текст",
                onClick: () => {
                  void navigator.clipboard?.writeText(text).catch(() => undefined);
                },
              },
            );
          },
        },
        initial.revision,
      ),
  );

  // Есть что дописать с прошлого раза: один раз при открытии.
  // biome-ignore lint/correctness/useExhaustiveDependencies: именно один раз
  useEffect(() => {
    if (!stash) return;
    abandonedDrafts.delete(initial.id);
    autosave.edit(stash.draft);
    // Задача с тех пор изменилась: сначала решение человека, а не автозапись.
    if (stash.revision !== initial.revision) autosave.markConflict();
  }, []);

  useEffect(() => {
    autosave.attach();
    return () => autosave.release();
  }, [autosave]);

  const board = useLive(useCallback(() => api.boardView(task.board_id), [task.board_id]));

  // Конфликт при сохранении: подтягиваем свежую версию и спрашиваем.
  useEffect(() => {
    if (state.status === "gone") setGone(true);
    if (state.status !== "conflict") return;
    let stale = false;
    api.task(initial.id).then(
      (fresh) => {
        if (!stale) setIncoming(fresh);
      },
      (error: unknown) => {
        if (stale) return;
        if (toApiError(error).kind === "not_found") setGone(true);
        else toasts.fail(error, "Не удалось получить свежую версию задачи.");
      },
    );
    return () => {
      stale = true;
    };
  }, [state.status, initial.id, toasts]);

  const applyTask = useCallback(
    (fresh: Task) => {
      savedScroll.current = {
        top: scroll.current?.scrollTop ?? 0,
        height: editorBox.current?.offsetHeight ?? 0,
      };
      setTask(fresh);
      setTitle(fresh.title);
      savedTitle.current = fresh.title;
      setBody(fresh.body);
      setGeneration((n) => n + 1);
      setIncoming(null);
      autosave.adopt(fresh.revision);
    },
    [autosave],
  );

  // Прокрутка после тихой подмены текста.
  // biome-ignore lint/correctness/useExhaustiveDependencies: срабатывает на смену поколения
  useEffect(() => {
    const saved = savedScroll.current;
    if (!saved || !scroll.current) return;
    const element = scroll.current;
    const restore = () => {
      element.scrollTop = saved.top;
    };
    restore();
    const timers = [60, 200, 500].map((ms) => window.setTimeout(restore, ms));
    const clear = window.setTimeout(() => {
      savedScroll.current = null;
    }, 600);
    return () => {
      for (const timer of timers) window.clearTimeout(timer);
      window.clearTimeout(clear);
    };
  }, [generation]);

  const check = useCallback(async () => {
    try {
      const fresh = await api.task(initial.id);
      // Ответ мог устареть, пока шёл запрос: своё сохранение уже новее него.
      const mine = autosave.state;
      if (fresh.revision <= mine.revision) return;
      if (autosave.busy) {
        recheck.current = true;
        return;
      }
      if (mine.pending === null && mine.status === "saved") {
        applyTask(fresh);
      } else {
        setIncoming(fresh);
      }
    } catch (error) {
      if (toApiError(error).kind === "not_found") setGone(true);
    }
  }, [autosave, applyTask, initial.id]);

  // Свои сохранения тоже порождают событие: пока идёт запрос, разбираем после него.
  // biome-ignore lint/correctness/useExhaustiveDependencies: срабатывает на каждое состояние автосохранения
  useEffect(() => {
    if (!autosave.busy && recheck.current) {
      recheck.current = false;
      void check();
    }
  }, [state, autosave, check]);

  useEffect(
    () =>
      api.onStoreChanged(() => {
        if (autosave.busy) recheck.current = true;
        else void check();
      }),
    [autosave, check],
  );

  /** Можно ли уйти: всё записано, либо человек сам решил отказаться от правок. */
  const ensureSaved = useCallback(async (): Promise<boolean> => {
    const saved = await autosave.flush();
    const current = autosave.state;
    if (saved || current.status === "gone") return true;
    const conflict = current.status === "conflict";
    const leave = await dialogs.confirm({
      title: "Не удалось сохранить",
      message: `${
        conflict ? "Задача изменилась в другом месте." : toApiError(current.error).message
      } Если уйти сейчас, последние правки пропадут.`,
      confirmLabel: "Уйти без сохранения",
      danger: true,
    });
    if (leave) autosave.discard();
    return leave;
  }, [autosave, dialogs]);
  const ensureSavedRef = useRef(ensureSaved);
  ensureSavedRef.current = ensureSaved;

  useEffect(() => api.onCloseRequested(() => ensureSavedRef.current()), []);

  const goBack = useCallback(async () => {
    if (await ensureSaved()) onBack(task.board_id);
  }, [ensureSaved, onBack, task.board_id]);
  const goBackRef = useRef(goBack);
  goBackRef.current = goBack;

  useEffect(() => {
    const flush = () => void autosave.flush();
    const onKey = (event: KeyboardEvent) => {
      if (event.metaKey && !event.shiftKey && !event.altKey) {
        // В редакторе Cmd+[ уменьшает вложенность списка, а не уходит со страницы.
        if (event.target instanceof Element && event.target.closest(".ProseMirror")) {
          if (event.key.toLowerCase() === "s") {
            event.preventDefault();
            flush();
          }
          return;
        }
        if (event.key.toLowerCase() === "s") {
          event.preventDefault();
          flush();
        } else if (event.key === "[") {
          event.preventDefault();
          event.stopImmediatePropagation();
          void goBackRef.current();
        }
        return;
      }
      if (event.key !== "Escape" || event.defaultPrevented) return;
      const target = event.target;
      if (target instanceof Element) {
        const tag = target.tagName;
        if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
        if (target.closest(".ProseMirror, [contenteditable=true]")) return;
      }
      if (document.querySelector("dialog[open], .due-popover, .due-suggest, [role=menu]")) return;
      void goBackRef.current();
    };
    const onVisibility = () => {
      if (document.visibilityState === "hidden") flush();
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("blur", flush);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("blur", flush);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [autosave]);

  const moveTo = async (columnId: number) => {
    if (columnId === task.column_id) return;
    await autosave.flush();
    if (autosave.state.status === "conflict") return;
    try {
      const count = board.data?.columns.find((c) => c.column.id === columnId)?.cards.length ?? 0;
      await api.moveTask(task.id, columnId, count);
      const fresh = await api.task(task.id);
      setTask((current) => ({ ...current, column_id: fresh.column_id }));
      if (!autosave.hasLocalEdits) autosave.adopt(fresh.revision);
      board.reload();
    } catch (error) {
      toasts.fail(error, "Не удалось перенести задачу.");
    }
  };

  const remove = async () => {
    const ok = await dialogs.confirm({
      title: "Удалить задачу?",
      message: `«${title || task.title}» исчезнет вместе с чек-листами и напоминаниями. Отменить нельзя.`,
      confirmLabel: "Удалить",
      danger: true,
    });
    if (!ok) return;
    try {
      await api.deleteTask(task.id);
      autosave.dispose();
      onBack(task.board_id);
    } catch (error) {
      toasts.fail(error, "Не удалось удалить задачу.");
    }
  };

  const menu: MenuEntry[] = [
    { label: "Удалить задачу…", danger: true, onSelect: () => void remove() },
  ];

  if (gone) {
    return (
      <section className="task-page" aria-label="Задача">
        <EmptyState
          title="Задача удалена"
          hint="Её удалили в другом месте. Правки в ней сохранить нельзя."
          action={
            <button type="button" className="btn btn-primary" onClick={() => onBack(task.board_id)}>
              Вернуться на доску
            </button>
          }
        />
      </section>
    );
  }

  const columns = board.data?.columns ?? [];
  const boardName = board.data?.board.name ?? "Доска";

  return (
    <section className="task-page" aria-label={`Задача: ${title}`}>
      <header className="task-bar">
        <nav className="task-crumbs" aria-label="Расположение">
          <button
            type="button"
            className="btn btn-quiet task-crumb-board"
            onClick={() => void goBack()}
          >
            <Icon name="left" />
            <span>{boardName}</span>
          </button>
          <span className="task-crumb-sep" aria-hidden="true">
            /
          </span>
          <select
            className="select task-column-select"
            aria-label="Колонка"
            value={task.column_id}
            disabled={columns.length === 0}
            onChange={(event) => void moveTo(Number(event.target.value))}
          >
            {columns.length === 0 && <option value={task.column_id}>…</option>}
            {columns.map((c) => (
              <option key={c.column.id} value={c.column.id}>
                {c.column.name}
              </option>
            ))}
          </select>
        </nav>
        <SaveStatus state={state} onRetry={() => void autosave.flush()} />
        <MenuButton label="Действия с задачей" entries={menu} />
      </header>
      {incoming && (
        <div className="task-banner" role="alert">
          <span>Задача изменилась в другом месте.</span>
          <button type="button" className="btn" onClick={() => applyTask(incoming)}>
            Загрузить новую
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => {
              autosave.keepMine(incoming.revision);
              setIncoming(null);
            }}
          >
            Оставить мою
          </button>
        </div>
      )}
      <div className="task-scroll" ref={scroll}>
        <div className="task-column">
          <input
            ref={titleInput}
            className="task-title"
            value={title}
            placeholder="Название задачи"
            aria-label="Название задачи"
            onChange={(event) => {
              setTitle(event.target.value);
              const trimmed = event.target.value.trim();
              // Пусто или как уже записано: отправлять нечего, а набранное ранее — снять.
              if (trimmed === "" || trimmed === savedTitle.current) autosave.clear("title");
              else autosave.edit({ title: trimmed });
            }}
            onBlur={() => {
              if (title.trim() === "") setTitle(savedTitle.current);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.nativeEvent.isComposing) {
                event.preventDefault();
                editorBox.current?.querySelector<HTMLElement>(".ProseMirror")?.focus();
              }
            }}
          />
          {/* biome-ignore lint/a11y/noStaticElementInteractions: только перехватывает сочетание, не элемент управления */}
          <div
            ref={editorBox}
            className="task-editor"
            style={savedScroll.current ? { minHeight: savedScroll.current.height } : undefined}
            onKeyDown={(event) => {
              // Cmd+[ в редакторе — «убрать вложенность списка», а не «назад».
              if (event.metaKey && event.key === "[") event.stopPropagation();
            }}
          >
            <MarkdownEditor
              key={generation}
              initialValue={body}
              label="Текст задачи"
              placeholder="Пишите здесь. «/» — меню блоков, «@» в пункте чек-листа — срок."
              onChange={(markdown) => autosave.edit({ body: markdown })}
            />
          </div>
        </div>
      </div>
    </section>
  );
}
