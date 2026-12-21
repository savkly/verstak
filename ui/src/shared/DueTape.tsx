import type { Due } from "../api";
import { formatDue, isOverdue } from "./dates";
import "./tape.css";

interface DueTapeProps {
  due: Due;
  now: Date;
  /** `strip` — лента на карточке, `inline` — ровная метка в строке списка. */
  variant?: "strip" | "inline";
}

/** Срок в виде полоски малярного скотча; просроченный — красноватая. */
export function DueTape({ due, now, variant = "strip" }: DueTapeProps) {
  const late = isOverdue(due, now);
  return (
    <span className={`tape tape-${variant}${late ? " tape-late" : ""}`}>{formatDue(due, now)}</span>
  );
}
