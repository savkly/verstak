import { useCallback, useEffect, useRef, useState } from "react";
import { api, type BoardId, type Template } from "../api";
import { MarkdownEditor } from "../editor/MarkdownEditor";
import { useApp } from "../shared/AppContext";
import { useDialogs } from "../shared/dialogs";
import { Icon } from "../shared/icons";
import { Screen } from "../shared/Screen";
import { EmptyState, ErrorState, LoadingState } from "../shared/states";
import { useToasts } from "../shared/toasts";
import { useLive } from "../shared/useLive";
import "./templates.css";

const SUBSTITUTIONS: { code: string; meaning: string }[] = [
  { code: "{{дата}}", meaning: "сегодняшняя дата" },
  { code: "{{дата+3}}", meaning: "дата через 3 дня" },
  { code: "{{время}}", meaning: "текущее время" },
  { code: "{{доска}}", meaning: "название доски" },
  { code: "{{название}}", meaning: "название задачи" },
];
const EVENT_SUBSTITUTIONS: { code: string; meaning: string }[] = [
  { code: "{{место}}", meaning: "место встречи" },
  { code: "{{участники}}", meaning: "участники через запятую" },
  { code: "{{ссылка}}", meaning: "ссылка на встречу" },
  { code: "{{описание}}", meaning: "описание из календаря" },
];

export function TemplatesScreen({ boardId }: { boardId: BoardId }) {
  const { boards, goBack, refresh, confirmLeave } = useApp();
  const toasts = useToasts();
  const boardName = boards?.find((b) => b.id === boardId)?.name ?? "Доска";
  const load = useCallback(() => api.templates(boardId), [boardId]);
  const { data, error, loading, reload } = useLive(load);
  const [selectedId, setSelectedId] = useState<number | null>(null);

  const selected = data?.find((t) => t.id === selectedId) ?? data?.[0] ?? null;

  const select = (id: number) => {
    if (id === selected?.id) return;
    confirmLeave()
      .then((ok) => {
        if (ok) setSelectedId(id);
      })
      .catch((e: unknown) => toasts.fail(e));
  };

  const create = () => {
    api
      .createTemplate({ board_id: boardId, name: "Новый шаблон", body: "", is_default: false })
      .then((template) => {
        setSelectedId(template.id);
        reload();
      })
      .catch((e: unknown) => toasts.fail(e, "Не удалось создать шаблон."));
  };

  return (
    <Screen
      title="Шаблоны"
      subtitle={`Доска «${boardName}»`}
      lead={
        <button
          type="button"
          className="icon-btn"
          aria-label={`Назад к доске «${boardName}»`}
          onClick={() => goBack({ name: "board", boardId })}
        >
          <Icon name="arrowLeft" />
        </button>
      }
      actions={
        <button type="button" className="btn" onClick={create}>
          <Icon name="plus" size={14} /> Новый шаблон
        </button>
      }
    >
      {loading ? (
        <LoadingState />
      ) : data === null ? (
        <ErrorState error={error} onRetry={reload} />
      ) : data.length === 0 ? (
        <EmptyState
          title="Шаблонов пока нет"
          hint="Шаблон наполняет новые задачи доски: чек-лист, разделы, сроки. Один из них можно сделать шаблоном по умолчанию."
          action={
            <button type="button" className="btn btn-primary" onClick={create}>
              Создать шаблон
            </button>
          }
        />
      ) : (
        <div className="tpl">
          <ul className="tpl-list" aria-label="Шаблоны доски">
            {data.map((template) => (
              <li key={template.id}>
                <button
                  type="button"
                  className={`tpl-item${template.id === selected?.id ? " tpl-item-active" : ""}`}
                  aria-current={template.id === selected?.id}
                  onClick={() => select(template.id)}
                >
                  <span className="tpl-item-name">{template.name}</span>
                  {template.is_default && <span className="tpl-badge">по умолчанию</span>}
                </button>
              </li>
            ))}
          </ul>
          {selected && (
            <TemplateEditor
              key={selected.id}
              template={selected}
              onChanged={() => {
                refresh();
                reload();
              }}
              onDeleted={() => {
                setSelectedId(null);
                reload();
              }}
            />
          )}
        </div>
      )}
    </Screen>
  );
}

interface EditorProps {
  template: Template;
  onChanged: () => void;
  onDeleted: () => void;
}

interface Draft {
  name: string;
  body: string;
  isDefault: boolean;
}

const draftOf = (t: Template): Draft => ({ name: t.name, body: t.body, isDefault: t.is_default });
const sameDraft = (a: Draft, b: Draft) =>
  a.name === b.name && a.body === b.body && a.isDefault === b.isDefault;

function TemplateEditor({ template, onChanged, onDeleted }: EditorProps) {
  const { registerGuard } = useApp();
  const toasts = useToasts();
  const dialogs = useDialogs();
  const [saved, setSaved] = useState<Draft>(() => draftOf(template));
  const [draft, setDraft] = useState<Draft>(() => draftOf(template));
  const [editorKey, setEditorKey] = useState(0);
  const [busy, setBusy] = useState(false);
  const dirty = !sameDraft(draft, saved);

  // Шаблон изменили снаружи (терминал): если у нас нет правок, показываем новое.
  const server = draftOf(template);
  if (!sameDraft(server, saved) && !dirty && !busy) {
    setSaved(server);
    setDraft(server);
    setEditorKey((key) => key + 1);
  }

  /** `true`, если сохранено. */
  const save = (): Promise<boolean> => {
    const name = draft.name.trim();
    if (!name) {
      toasts.show("У шаблона должно быть название.");
      return Promise.resolve(false);
    }
    setBusy(true);
    return api
      .updateTemplate(template.id, { name, body: draft.body, is_default: draft.isDefault })
      .then((updated) => {
        const next = draftOf(updated);
        setSaved(next);
        setDraft((current) => (current.body === draft.body ? next : current));
        toasts.show("Шаблон сохранён.");
        onChanged();
        return true;
      })
      .catch((e: unknown) => {
        toasts.fail(e, "Не удалось сохранить шаблон.");
        return false;
      })
      .finally(() => setBusy(false));
  };

  // Страж видит самое свежее состояние через ref: он регистрируется один раз.
  const latest = useRef({ dirty, save, name: saved.name });
  useEffect(() => {
    latest.current = { dirty, save, name: saved.name };
  });
  useEffect(
    () =>
      registerGuard(async () => {
        const now = latest.current;
        if (!now.dirty) return true;
        const answer = await dialogs.choose({
          title: `Сохранить изменения шаблона «${now.name}»?`,
          message: "Если не сохранить, правки пропадут.",
          choices: [
            { value: "discard", label: "Не сохранять" },
            { value: "stay", label: "Остаться" },
            { value: "save", label: "Сохранить", primary: true },
          ],
        });
        if (answer === "save") return latest.current.save();
        return answer === "discard";
      }),
    [registerGuard, dialogs],
  );

  const remove = () => {
    dialogs
      .confirm({
        title: `Удалить шаблон «${saved.name}»?`,
        message: "Уже созданные задачи не изменятся.",
        confirmLabel: "Удалить шаблон",
        danger: true,
      })
      .then((ok) => (ok ? api.deleteTemplate(template.id).then(onDeleted) : undefined))
      .catch((e: unknown) => toasts.fail(e, "Не удалось удалить шаблон."));
  };

  return (
    <div className="tpl-editor">
      <div className="tpl-fields">
        <label className="field tpl-name">
          <span className="field-label">Название</span>
          <input
            className="input"
            value={draft.name}
            onChange={(e) => setDraft({ ...draft, name: e.target.value })}
          />
        </label>
        <label className="tpl-default">
          <input
            type="checkbox"
            checked={draft.isDefault}
            onChange={(e) => setDraft({ ...draft, isDefault: e.target.checked })}
          />
          По умолчанию для новых задач
        </label>
      </div>

      <div className="tpl-body">
        <span className="field-label">Содержимое</span>
        <div className="tpl-md">
          <MarkdownEditor
            key={editorKey}
            initialValue={draft.body}
            label="Содержимое шаблона"
            placeholder="Что должно быть в новой задаче"
            onChange={(body) => setDraft((current) => ({ ...current, body }))}
          />
        </div>
      </div>

      <details className="tpl-help">
        <summary>Подстановки</summary>
        <p>
          При создании задачи эти метки заменяются значениями. Регистр и пробелы внутри скобок не
          важны.
        </p>
        <dl>
          {SUBSTITUTIONS.map((s) => (
            <div key={s.code}>
              <dt>
                <code>{s.code}</code>
              </dt>
              <dd>{s.meaning}</dd>
            </div>
          ))}
        </dl>
        <p>Для задач из встреч календаря:</p>
        <dl>
          {EVENT_SUBSTITUTIONS.map((s) => (
            <div key={s.code}>
              <dt>
                <code>{s.code}</code>
              </dt>
              <dd>{s.meaning}</dd>
            </div>
          ))}
        </dl>
        <p>
          Срок у чекбокса пишется в конце: <code>- [ ] Позвонить @{"{{дата+3}}"}</code>.
        </p>
      </details>

      <div className="tpl-actions">
        <button type="button" className="btn btn-quiet tpl-delete" onClick={remove}>
          <Icon name="trash" size={14} /> Удалить шаблон
        </button>
        <span className="tpl-status">{dirty ? "Есть несохранённые изменения" : ""}</span>
        <button
          type="button"
          className="btn btn-primary"
          disabled={!dirty || busy}
          onClick={() => {
            save();
          }}
        >
          Сохранить
        </button>
      </div>
    </div>
  );
}
