import type { ReactNode } from "react";
import "./screen.css";

interface ScreenProps {
  title: string;
  subtitle?: string;
  /** Что слева от заголовка (кнопка «назад»). */
  lead?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  /** Тело без отступов и прокрутки — для доски. */
  bleed?: boolean;
}

/** Шапка и прокручиваемое тело экрана. */
export function Screen({ title, subtitle, lead, actions, children, bleed }: ScreenProps) {
  return (
    <section className="screen" aria-label={title}>
      <header className="screen-header">
        {lead}
        <div className="screen-titles">
          <h1 className="screen-title">{title}</h1>
          {subtitle && <p className="screen-subtitle">{subtitle}</p>}
        </div>
        {actions && <div className="screen-actions">{actions}</div>}
      </header>
      <div className={bleed ? "screen-body screen-body-bleed" : "screen-body"}>{children}</div>
    </section>
  );
}
