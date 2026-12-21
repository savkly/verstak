import { useEffect, useRef, useState } from "react";
import { api, type Due } from "../../api";
import { dueDate } from "./format";
import "./due.css";

interface Preset {
  label: string;
  text: string;
}

const PRESETS: Preset[] = [
  { label: "Сегодня", text: "сегодня" },
  { label: "Завтра", text: "завтра" },
  { label: "Послезавтра", text: "послезавтра" },
  { label: "Понедельник", text: "понедельник" },
  { label: "Через неделю", text: "через неделю" },
];

interface Option {
  id: string;
  label: string;
  hint: string;
  due: Due;
}

export interface SuggestKeyHandler {
  current: ((event: KeyboardEvent) => boolean) | null;
}

interface Props {
  query: string;
  left: number;
  top: number;
  onPick: (due: Due) => void;
  onClose: () => void;
  keys: { current: SuggestKeyHandler["current"] };
}

/** Подсказка после «@» в пункте чек-листа: быстрые сроки и то, что человек печатает. */
export function DueSuggest({ query, left, top, onPick, onClose, keys }: Props) {
  const [presets, setPresets] = useState<Map<string, Due>>(new Map());
  const [typed, setTyped] = useState<{ query: string; due: Due | null } | null>(null);
  const [active, setActive] = useState(0);
  const pickWhenReady = useRef(false);
  const trimmed = query.trim();

  useEffect(() => {
    let stale = false;
    void Promise.all(
      PRESETS.map((preset) =>
        api.parseDue(preset.text).then(
          (due) => [preset.text, due] as const,
          () => [preset.text, null] as const,
        ),
      ),
    ).then((pairs) => {
      if (stale) return;
      const next = new Map<string, Due>();
      for (const [text, due] of pairs) if (due) next.set(text, due);
      setPresets(next);
    });
    return () => {
      stale = true;
    };
  }, []);

  // Устаревшие ответы отбрасываем: пока шёл запрос, текст мог измениться.
  useEffect(() => {
    if (trimmed === "") return;
    let stale = false;
    api.parseDue(trimmed).then(
      (due) => {
        if (!stale) setTyped({ query: trimmed, due });
      },
      () => {
        if (!stale) setTyped({ query: trimmed, due: null });
      },
    );
    return () => {
      stale = true;
    };
  }, [trimmed]);

  const now = new Date();
  const pending = trimmed !== "" && typed?.query !== trimmed;
  const options: Option[] = [];
  if (!pending && typed?.due) {
    options.push({ id: "typed", label: trimmed, hint: dueDate(typed.due, now), due: typed.due });
  }
  for (const preset of PRESETS) {
    const due = presets.get(preset.text);
    if (!due) continue;
    if (trimmed !== "" && !preset.label.toLowerCase().startsWith(trimmed.toLowerCase())) continue;
    if (options.some((option) => option.due === due && option.id === "typed")) continue;
    options.push({ id: preset.text, label: preset.label, hint: dueDate(due, now), due });
  }

  const index = Math.min(active, Math.max(options.length - 1, 0));
  const first = options[0];

  useEffect(() => {
    if (pickWhenReady.current && !pending && first) {
      pickWhenReady.current = false;
      onPick(first.due);
    }
  });

  useEffect(() => {
    keys.current = (event) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
        return true;
      }
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        if (options.length === 0) return false;
        event.preventDefault();
        const step = event.key === "ArrowDown" ? 1 : -1;
        setActive((index + step + options.length) % options.length);
        return true;
      }
      if (event.key === "Enter" || event.key === "Tab") {
        if (event.shiftKey) return false;
        if (pending) {
          event.preventDefault();
          pickWhenReady.current = true;
          return true;
        }
        const option = options[index];
        if (!option) return false;
        event.preventDefault();
        onPick(option.due);
        return true;
      }
      return false;
    };
    return () => {
      keys.current = null;
    };
  });

  const nothing = !pending && options.length === 0;
  return (
    <div
      className="due-suggest"
      style={{ left, top }}
      role="listbox"
      aria-label="Срок"
      onMouseDown={(event) => event.preventDefault()}
    >
      {options.map((option, i) => (
        <button
          key={option.id}
          type="button"
          role="option"
          aria-selected={i === index}
          className={i === index ? "due-suggest-item active" : "due-suggest-item"}
          onMouseEnter={() => setActive(i)}
          onClick={() => onPick(option.due)}
        >
          <span>{option.label}</span>
          <span className="due-suggest-hint">{option.hint}</span>
        </button>
      ))}
      {nothing && (
        <div className="due-suggest-empty">Не похоже на срок. Попробуйте «завтра 15:00».</div>
      )}
    </div>
  );
}
