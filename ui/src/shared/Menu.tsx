import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "./icons";
import "./menu.css";

export type MenuEntry =
  | {
      kind?: "item";
      label: string;
      onSelect: () => void;
      danger?: boolean;
      disabled?: boolean;
      /** Почему пункт недоступен — мелким шрифтом под названием. */
      hint?: string;
      checked?: boolean;
    }
  | { kind: "heading"; label: string }
  | { kind: "separator" };

interface MenuButtonProps {
  /** Подпись для средств доступности. */
  label: string;
  entries: MenuEntry[];
  icon?: IconName;
  /** Текст на кнопке; без него кнопка — только иконка. */
  text?: string;
  className?: string;
  align?: "start" | "end";
}

interface Position {
  left: number;
  top: number;
}

/** Кнопка с выпадающим меню. Меню выводится поверх всего, чтобы его не обрезали колонки. */
export function MenuButton({
  label,
  entries,
  icon = "more",
  text,
  className,
  align = "end",
}: MenuButtonProps) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const menuId = useId();

  const close = useCallback((restoreFocus: boolean) => {
    setOpen(false);
    if (restoreFocus) trigger.current?.focus();
  }, []);

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className={className ?? "icon-btn"}
        aria-label={text ? undefined : label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onPointerDown={(event) => event.stopPropagation()}
        onClick={(event) => {
          event.stopPropagation();
          setOpen((current) => !current);
        }}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === "ArrowDown") {
            event.preventDefault();
            setOpen(true);
          }
        }}
      >
        <Icon name={icon} />
        {text && <span>{text}</span>}
        {text && <Icon name="chevronDown" size={12} />}
      </button>
      {open &&
        trigger.current &&
        createPortal(
          <MenuPopup
            id={menuId}
            label={label}
            anchor={trigger.current}
            align={align}
            entries={entries}
            onClose={close}
          />,
          document.body,
        )}
    </>
  );
}

interface PopupProps {
  id: string;
  label: string;
  anchor: HTMLElement;
  align: "start" | "end";
  entries: MenuEntry[];
  onClose: (restoreFocus: boolean) => void;
}

function MenuPopup({ id, label, anchor, align, entries, onClose }: PopupProps): ReactNode {
  const root = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState<Position | null>(null);
  let separators = 0;

  useLayoutEffect(() => {
    const menu = root.current;
    if (!menu) return;
    const rect = anchor.getBoundingClientRect();
    const width = menu.offsetWidth;
    const height = menu.offsetHeight;
    const left = align === "end" ? rect.right - width : rect.left;
    const below = rect.bottom + 4;
    const top = below + height > window.innerHeight - 8 ? rect.top - height - 4 : below;
    setPosition({
      left: Math.max(8, Math.min(left, window.innerWidth - width - 8)),
      top: Math.max(8, top),
    });
  }, [anchor, align]);

  useEffect(() => {
    root.current?.querySelector<HTMLElement>('[role="menuitem"]:not(:disabled)')?.focus();
    const away = (event: Event) => {
      if (event.target instanceof Node && !root.current?.contains(event.target)) onClose(false);
    };
    const leave = () => onClose(false);
    document.addEventListener("pointerdown", away, true);
    window.addEventListener("resize", leave);
    window.addEventListener("blur", leave);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      window.removeEventListener("resize", leave);
      window.removeEventListener("blur", leave);
    };
  }, [onClose]);

  const move = (step: 1 | -1 | "first" | "last") => {
    const items = [
      ...(root.current?.querySelectorAll<HTMLElement>('[role="menuitem"]:not(:disabled)') ?? []),
    ];
    if (items.length === 0) return;
    const index = items.indexOf(document.activeElement as HTMLElement);
    const next =
      step === "first"
        ? 0
        : step === "last"
          ? items.length - 1
          : (index + step + items.length) % items.length;
    items[next]?.focus();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    event.stopPropagation();
    switch (event.key) {
      case "Escape":
        event.preventDefault();
        onClose(true);
        break;
      case "ArrowDown":
        event.preventDefault();
        move(1);
        break;
      case "ArrowUp":
        event.preventDefault();
        move(-1);
        break;
      case "Home":
        event.preventDefault();
        move("first");
        break;
      case "End":
        event.preventDefault();
        move("last");
        break;
      case "Tab":
        onClose(false);
        break;
    }
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: контейнер меню только перехватывает всплытие событий из портала
    <div
      ref={root}
      id={id}
      role="menu"
      aria-label={label}
      className="menu"
      style={
        position
          ? { left: position.left, top: position.top }
          : { left: 0, top: 0, visibility: "hidden" }
      }
      onKeyDown={onKeyDown}
      onClick={(event) => event.stopPropagation()}
      onPointerDown={(event) => event.stopPropagation()}
    >
      {entries.map((entry) => {
        if (entry.kind === "separator") {
          separators += 1;
          return <hr key={`sep-${separators}`} className="menu-separator" />;
        }
        if (entry.kind === "heading") {
          return (
            <div key={`head-${entry.label}`} className="menu-heading" role="presentation">
              {entry.label}
            </div>
          );
        }
        return (
          <button
            key={entry.label}
            type="button"
            role="menuitem"
            className={`menu-item${entry.danger ? " menu-item-danger" : ""}`}
            disabled={entry.disabled}
            onClick={() => {
              onClose(true);
              entry.onSelect();
            }}
          >
            <span className="menu-check">{entry.checked && <Icon name="check" size={12} />}</span>
            <span className="menu-item-text">
              {entry.label}
              {entry.hint && <span className="menu-hint">{entry.hint}</span>}
            </span>
          </button>
        );
      })}
    </div>
  );
}
