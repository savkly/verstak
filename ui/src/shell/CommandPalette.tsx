import { useEffect, useMemo, useRef, useState } from "react";
import { api, type SearchHit } from "../api";
import { useApp } from "../shared/AppContext";
import { Dialog } from "../shared/Dialog";
import { Icon, type IconName } from "../shared/icons";
import type { Route } from "../shared/route";
import "./palette.css";

interface Entry {
  key: string;
  label: string;
  hint: string;
  icon: IconName;
  route: Route;
}

/** ⌘K: переход к экранам и доскам, поиск задач. */
export function CommandPalette({ onClose }: { onClose: () => void }) {
  const { boards, navigate } = useApp();
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const text = query.trim().toLowerCase();

  useEffect(() => {
    input.current?.focus();
  }, []);

  useEffect(() => {
    if (!text) {
      setHits([]);
      return;
    }
    let stale = false;
    const timer = window.setTimeout(() => {
      api
        .search(text)
        .then((found) => {
          if (!stale) setHits(found);
        })
        .catch(() => {
          if (!stale) setHits([]);
        });
    }, 120);
    return () => {
      stale = true;
      window.clearTimeout(timer);
    };
  }, [text]);

  const entries = useMemo<Entry[]>(() => {
    const places: Entry[] = (
      [
        { key: "today", label: "Сегодня", hint: "Экран", icon: "today", route: { name: "today" } },
        {
          key: "calendar",
          label: "Календарь",
          hint: "Экран",
          icon: "calendar",
          route: { name: "calendar" },
        },
        ...(boards ?? []).map(
          (board): Entry => ({
            key: `board-${board.id}`,
            label: board.name,
            hint: "Доска",
            icon: "board",
            route: { name: "board", boardId: board.id },
          }),
        ),
      ] satisfies Entry[]
    ).filter((entry) => !text || entry.label.toLowerCase().includes(text));
    const tasks: Entry[] = hits.map((hit) => ({
      key: `task-${hit.task_id}`,
      label: hit.title,
      hint: `${hit.board_name} · ${hit.column_name}`,
      icon: "template",
      route: { name: "task", taskId: hit.task_id },
    }));
    return [...places, ...tasks];
  }, [boards, hits, text]);

  const current = Math.min(active, entries.length - 1);

  const run = (entry: Entry | undefined) => {
    if (!entry) return;
    navigate(entry.route);
    onClose();
  };

  return (
    <Dialog title="Поиск и переход" onClose={onClose} width={520} className="palette" hideTitle>
      <div className="palette-field">
        <Icon name="search" />
        <input
          ref={input}
          className="palette-input"
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-list"
          aria-activedescendant={entries[current] ? `palette-${entries[current].key}` : undefined}
          aria-label="Поиск задач и переход к доскам"
          placeholder="Найти задачу или перейти к доске"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setActive(0);
          }}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown") {
              event.preventDefault();
              setActive(Math.min(current + 1, entries.length - 1));
            } else if (event.key === "ArrowUp") {
              event.preventDefault();
              setActive(Math.max(current - 1, 0));
            } else if (event.key === "Enter" && !event.nativeEvent.isComposing) {
              event.preventDefault();
              run(entries[current]);
            }
          }}
        />
      </div>
      <div id="palette-list" className="palette-list" role="listbox" aria-label="Результаты">
        {entries.map((entry, index) => (
          // biome-ignore lint/a11y/useKeyWithClickEvents: с клавиатуры список ведёт поле ввода через aria-activedescendant
          <div
            key={entry.key}
            id={`palette-${entry.key}`}
            role="option"
            tabIndex={-1}
            aria-selected={index === current}
            className={`palette-item${index === current ? " palette-item-active" : ""}`}
            onMouseMove={() => setActive(index)}
            onClick={() => run(entry)}
          >
            <Icon name={entry.icon} />
            <span className="palette-label">{entry.label}</span>
            <span className="palette-hint">{entry.hint}</span>
          </div>
        ))}
        {entries.length === 0 && <div className="palette-none">Ничего не найдено.</div>}
      </div>
    </Dialog>
  );
}
