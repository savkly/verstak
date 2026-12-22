import { useEffect, useRef, useState } from "react";
import { Icon } from "../shared/icons";

interface Props {
  onCreate: (name: string) => Promise<boolean>;
}

/** «Добавить колонку» в конце доски: кнопка, которая превращается в поле ввода. */
export function AddColumn({ onCreate }: Props) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) input.current?.focus();
  }, [open]);

  if (!open) {
    return (
      <button
        type="button"
        className="add-column add-column-compact"
        aria-label="Добавить колонку"
        title="Добавить колонку"
        onClick={() => setOpen(true)}
      >
        <Icon name="plus" size={14} />
      </button>
    );
  }

  const close = () => {
    setOpen(false);
    setName("");
  };

  return (
    <div className="add-column add-column-open">
      <input
        ref={input}
        className="input"
        aria-label="Название новой колонки"
        placeholder="Название колонки"
        value={name}
        onChange={(event) => setName(event.target.value)}
        onBlur={() => {
          if (!name.trim()) close();
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            close();
          } else if (event.key === "Enter" && name.trim() && !event.nativeEvent.isComposing) {
            event.preventDefault();
            const text = name.trim();
            onCreate(text).then((ok) => {
              if (ok) close();
            });
          }
        }}
      />
      <span className="composer-hint">Enter — создать, Esc — отмена</span>
    </div>
  );
}
