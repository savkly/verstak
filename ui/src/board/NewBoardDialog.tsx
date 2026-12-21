import { type FormEvent, useEffect, useRef, useState } from "react";
import { api, type Board, type NewColumn } from "../api";
import { Dialog } from "../shared/Dialog";
import { Icon } from "../shared/icons";
import { useToasts } from "../shared/toasts";

interface Preset {
  name: string;
  columns: NewColumn[];
}

const col = (name: string, is_done = false): NewColumn => ({ name, is_done });

export const PRESETS: Preset[] = [
  { name: "Простая", columns: [col("Сделать"), col("В работе"), col("Готово", true)] },
  {
    name: "Разработка",
    columns: [col("Бэклог"), col("В работе"), col("Проверка"), col("Готово", true)],
  },
  {
    name: "Контент",
    columns: [col("Идеи"), col("Черновики"), col("Редактура"), col("Опубликовано", true)],
  },
];

interface Props {
  onClose: () => void;
  onCreated: (board: Board) => void;
}

/** Создание доски: имя и колонки из заготовки, которые можно поправить. */
export function NewBoardDialog({ onClose, onCreated }: Props) {
  const toasts = useToasts();
  const [name, setName] = useState("");
  const [preset, setPreset] = useState(0);
  const [columns, setColumns] = useState<NewColumn[]>(PRESETS[0]?.columns ?? []);
  const [busy, setBusy] = useState(false);
  const nameInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    nameInput.current?.focus();
  }, []);

  const choosePreset = (index: number) => {
    setPreset(index);
    setColumns((PRESETS[index]?.columns ?? []).map((c) => ({ ...c })));
  };
  const edit = (index: number, patch: Partial<NewColumn>) =>
    setColumns((current) => current.map((c, i) => (i === index ? { ...c, ...patch } : c)));

  const cleaned = columns
    .filter((c) => c.name.trim() !== "")
    .map((c) => ({ ...c, name: c.name.trim() }));
  const valid = name.trim() !== "" && cleaned.length > 0;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!valid || busy) return;
    setBusy(true);
    api
      .createBoard(name.trim(), cleaned)
      .then(onCreated)
      .catch((e: unknown) => {
        toasts.fail(e, "Не удалось создать доску.");
        setBusy(false);
      });
  };

  return (
    <Dialog title="Новая доска" onClose={onClose} width={460}>
      <form onSubmit={submit}>
        <label className="field">
          <span className="field-label">Название</span>
          <input
            ref={nameInput}
            className="input"
            value={name}
            placeholder="Например, «Работа»"
            onChange={(e) => setName(e.target.value)}
          />
        </label>

        <fieldset className="field newboard-presets">
          <legend className="field-label">Заготовка колонок</legend>
          <div className="newboard-segments">
            {PRESETS.map((item, index) => (
              <button
                key={item.name}
                type="button"
                className={`btn${preset === index ? " btn-selected" : ""}`}
                aria-pressed={preset === index}
                onClick={() => choosePreset(index)}
              >
                {item.name}
              </button>
            ))}
          </div>
        </fieldset>

        <div className="field">
          <span className="field-label">Колонки</span>
          <ul className="newboard-columns">
            {columns.map((c, index) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: у строк формы нет другого идентификатора
              <li key={index} className="newboard-column">
                <input
                  className="input"
                  aria-label={`Название колонки ${index + 1}`}
                  value={c.name}
                  onChange={(e) => edit(index, { name: e.target.value })}
                />
                <label className="newboard-done">
                  <input
                    type="checkbox"
                    checked={c.is_done}
                    onChange={(e) => edit(index, { is_done: e.target.checked })}
                  />
                  завершающая
                </label>
                <button
                  type="button"
                  className="icon-btn"
                  aria-label={`Убрать колонку ${c.name || index + 1}`}
                  disabled={columns.length === 1}
                  onClick={() => setColumns((current) => current.filter((_, i) => i !== index))}
                >
                  <Icon name="close" size={12} />
                </button>
              </li>
            ))}
          </ul>
          <button
            type="button"
            className="btn btn-quiet newboard-add"
            onClick={() => setColumns((current) => [...current, col("")])}
          >
            <Icon name="plus" size={12} /> Добавить колонку
          </button>
        </div>

        <div className="dialog-actions">
          <button type="button" className="btn" onClick={onClose}>
            Отмена
          </button>
          <button type="submit" className="btn btn-primary" disabled={!valid || busy}>
            Создать доску
          </button>
        </div>
      </form>
    </Dialog>
  );
}
