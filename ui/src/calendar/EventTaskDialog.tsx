import { useCallback, useState } from "react";
import { api, type CalendarEvent, type Task } from "../api";
import { useApp } from "../shared/AppContext";
import { Dialog } from "../shared/Dialog";
import { choiceFromValue, validChoiceValue } from "../shared/templateChoice";
import { useToasts } from "../shared/toasts";
import { useLive } from "../shared/useLive";

interface Props {
  event: CalendarEvent;
  onClose: () => void;
  onCreated: (task: Task) => void;
}

/** Выбор доски, колонки и шаблона для задачи из встречи. */
export function EventTaskDialog({ event, onClose, onCreated }: Props) {
  const { boards, navigate, refresh } = useApp();
  const toasts = useToasts();
  const [boardId, setBoardId] = useState<number | null>(boards?.[0]?.id ?? null);
  const [columnId, setColumnId] = useState<number | null>(null);
  const [choice, setChoice] = useState("default");
  const [busy, setBusy] = useState(false);

  const loadView = useCallback(
    () => (boardId === null ? Promise.resolve(null) : api.boardView(boardId)),
    [boardId],
  );
  const loadTemplates = useCallback(
    () => (boardId === null ? Promise.resolve([]) : api.templates(boardId)),
    [boardId],
  );
  const view = useLive(loadView).data;
  const templates = useLive(loadTemplates).data ?? [];

  const columns = view?.columns.map((entry) => entry.column) ?? [];
  const column =
    columns.find((c) => c.id === columnId) ?? columns.find((c) => !c.is_done) ?? columns[0];
  const validChoice = validChoiceValue(choice, templates);

  const create = () => {
    if (!column) return;
    setBusy(true);
    api
      .createTaskFromEvent(column.id, event, choiceFromValue(validChoice))
      .then((task) => {
        refresh();
        toasts.show("Задача создана.", {
          label: "Открыть",
          onClick: () => navigate({ name: "task", taskId: task.id }),
        });
        onCreated(task);
      })
      .catch((e: unknown) => {
        toasts.fail(e, "Не удалось создать задачу.");
        setBusy(false);
      });
  };

  return (
    <Dialog title="Задача из встречи" onClose={onClose}>
      <p className="dialog-text">«{event.title}»</p>
      {boards !== null && boards.length === 0 ? (
        <p className="dialog-text">Сначала создайте доску: в неё попадёт задача.</p>
      ) : (
        <>
          <label className="field">
            <span className="field-label">Доска</span>
            <select
              className="select"
              value={boardId ?? ""}
              onChange={(e) => {
                setBoardId(Number(e.target.value));
                setColumnId(null);
              }}
            >
              {boards?.map((board) => (
                <option key={board.id} value={board.id}>
                  {board.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span className="field-label">Колонка</span>
            <select
              className="select"
              value={column?.id ?? ""}
              onChange={(e) => setColumnId(Number(e.target.value))}
            >
              {columns.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span className="field-label">Шаблон</span>
            <select
              className="select"
              value={validChoice}
              onChange={(e) => setChoice(e.target.value)}
            >
              <option value="default">По умолчанию</option>
              <option value="empty">Пустая задача</option>
              {templates.map((t) => (
                <option key={t.id} value={`t:${t.id}`}>
                  {t.name}
                </option>
              ))}
            </select>
          </label>
        </>
      )}
      <div className="dialog-actions">
        <button type="button" className="btn" onClick={onClose}>
          Отмена
        </button>
        <button
          type="button"
          className="btn btn-primary"
          disabled={!column || busy}
          onClick={create}
        >
          Создать задачу
        </button>
      </div>
    </Dialog>
  );
}
