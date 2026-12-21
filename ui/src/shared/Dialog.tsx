import { type ReactNode, useEffect, useId, useRef } from "react";
import "./dialog.css";

interface DialogProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
  /** Ширина в пикселях. */
  width?: number;
  className?: string;
  /** Заголовок нужен средствам доступности, но на экране не показывается. */
  hideTitle?: boolean;
}

/**
 * Модальное окно на `<dialog>`: фокус удерживается внутри, Esc закрывает. Свой диалог, потому что
 * `window.confirm` в Tauri не работает.
 */
export function Dialog({
  title,
  onClose,
  children,
  width = 420,
  className,
  hideTitle,
}: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();

  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    if (typeof element.showModal === "function") {
      if (!element.open) element.showModal();
    } else {
      element.setAttribute("open", "");
    }
  }, []);

  return (
    <dialog
      ref={ref}
      className={`dialog ${className ?? ""}`}
      style={{ width }}
      aria-labelledby={titleId}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div className="dialog-body">
        <h2 id={titleId} className={hideTitle ? "visually-hidden" : "dialog-title"}>
          {title}
        </h2>
        {children}
      </div>
    </dialog>
  );
}
