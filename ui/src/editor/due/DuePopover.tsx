import { useEffect, useRef, useState } from "react";
import type { Due } from "../../api";
import { dueFullLabel, joinDue, splitDue } from "./format";
import "./due.css";

interface Props {
  /** `null` — срока ещё нет (открыто кнопкой «Срок»). */
  due: Due | null;
  left: number;
  top: number;
  onChange: (due: Due) => void;
  onRemove: () => void;
  onClose: () => void;
}

/** Поповер срока: дата и время обычными полями ввода и «Убрать срок». */
export function DuePopover({ due, left, top, onChange, onRemove, onClose }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const parts = due ? splitDue(due) : { date: "", time: null };
  const [date, setDate] = useState(parts.date);
  const [time, setTime] = useState(parts.time ?? "");

  useEffect(() => {
    const onPointerDown = (event: PointerEvent) => {
      if (ref.current && !ref.current.contains(event.target as Node)) onClose();
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    return () => document.removeEventListener("pointerdown", onPointerDown, true);
  }, [onClose]);

  useEffect(() => {
    ref.current?.querySelector<HTMLInputElement>("input[type=date]")?.focus();
  }, []);

  const commit = (nextDate: string, nextTime: string) => {
    if (!/^[12]\d{3}-\d{2}-\d{2}$/.test(nextDate)) return;
    onChange(joinDue(nextDate, nextTime === "" ? null : nextTime));
  };

  return (
    <div
      ref={ref}
      className="due-popover"
      style={{ left, top }}
      role="dialog"
      aria-label="Срок"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onClose();
        }
      }}
    >
      <div className="due-popover-title">{due ? dueFullLabel(due) : "Срок"}</div>
      <div className="due-popover-fields">
        <label>
          <span>Дата</span>
          <input
            type="date"
            value={date}
            onChange={(event) => {
              setDate(event.target.value);
              commit(event.target.value, time);
            }}
          />
        </label>
        <label>
          <span>Время</span>
          <input
            type="time"
            value={time}
            onChange={(event) => {
              setTime(event.target.value);
              commit(date, event.target.value);
            }}
          />
        </label>
      </div>
      {due && (
        <button type="button" className="due-popover-remove" onClick={onRemove}>
          Убрать срок
        </button>
      )}
    </div>
  );
}
