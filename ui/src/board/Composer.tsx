import { useEffect, useRef, useState } from "react";
import type { Template } from "../api";
import { Icon } from "../shared/icons";

interface ComposerProps {
  open: boolean;
  onOpen: () => void;
  onClose: () => void;
  /** Создаёт задачу; возвращает `false`, если не вышло и текст надо оставить. */
  onCreate: (title: string) => Promise<boolean>;
  templates: Template[];
  choice: string;
  onChoice: (value: string) => void;
}

/** Строка создания задачи внизу колонки: Enter создаёт и оставляет поле, Esc закрывает. */
export function Composer({
  open,
  onOpen,
  onClose,
  onCreate,
  templates,
  choice,
  onChoice,
}: ComposerProps) {
  const [title, setTitle] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const wasOpen = useRef(false);

  useEffect(() => {
    if (open && !wasOpen.current) {
      input.current?.focus({ preventScroll: true });
      // Прокручиваем только список колонки вниз: scrollIntoView сдвигал бы и доску вбок.
      const body = input.current?.closest(".lane-body");
      if (body) body.scrollTop = body.scrollHeight;
    }
    wasOpen.current = open;
  }, [open]);

  if (!open) {
    return (
      <button type="button" className="composer-open" onClick={onOpen}>
        <Icon name="plus" size={14} />
        Новая задача
      </button>
    );
  }

  const submit = () => {
    const text = title.trim();
    if (!text) return;
    setTitle("");
    onCreate(text).then((ok) => {
      if (!ok) setTitle((current) => (current ? current : text));
    });
  };

  const defaultName = templates.find((t) => t.is_default)?.name;

  return (
    <div className="composer">
      <input
        ref={input}
        className="input composer-input"
        aria-label="Название новой задачи"
        placeholder="Название задачи"
        value={title}
        onChange={(event) => setTitle(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.nativeEvent.isComposing) {
            event.preventDefault();
            submit();
          } else if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            setTitle("");
            onClose();
          }
        }}
      />
      <div className="composer-row">
        <select
          className="select composer-select"
          aria-label="Шаблон новой задачи"
          value={choice}
          onChange={(event) => onChoice(event.target.value)}
        >
          <option value="default">
            {defaultName ? `По умолчанию: ${defaultName}` : "По умолчанию"}
          </option>
          <option value="empty">Пустая</option>
          {templates.map((template) => (
            <option key={template.id} value={`t:${template.id}`}>
              {template.name}
            </option>
          ))}
        </select>
        <span className="composer-hint">Enter — создать, Esc — закрыть</span>
      </div>
    </div>
  );
}
