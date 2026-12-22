import type { CrepeBuilder } from "@milkdown/crepe/builder";
import { editorViewCtx } from "@milkdown/kit/core";
import { Selection } from "@milkdown/kit/prose/state";
import type { EditorView } from "@milkdown/kit/prose/view";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Due } from "../api";
import { api } from "../api";
import { useToasts } from "../shared/toasts";
import { createEditor } from "./crepe";
import { DuePopover } from "./due/DuePopover";
import { DueSuggest, type SuggestKeyHandler } from "./due/DueSuggest";
import {
  applySuggestion,
  type ChipTarget,
  checklistItemAtElement,
  chipOf,
  type DueHost,
  type SuggestState,
  setDue,
} from "./due/plugin";
import { externalUrl } from "./links";
import "./editor.css";

export interface MarkdownEditorProps {
  /** Начальный markdown. Чтобы загрузить другой текст, смените `key`. */
  initialValue: string;
  /** Вызывается при правке пользователем, но не при открытии. */
  onChange: (markdown: string) => void;
  placeholder?: string;
  /** Подпись для средств доступности. */
  label: string;
  autoFocus?: boolean;
}

interface Anchor {
  left: number;
  top: number;
}

interface PopoverState extends Anchor {
  paragraphPos: number;
  due: Due | null;
}

interface HoverState extends Anchor {
  paragraphPos: number;
}

const sameText = (a: string, b: string) => a.trimEnd() === b.trimEnd();

/** WYSIWYG-редактор markdown. Используется на странице задачи и в редакторе шаблонов. */
export function MarkdownEditor(props: MarkdownEditorProps) {
  const { initialValue, label, autoFocus, placeholder = "Пишите здесь…" } = props;
  const wrapperRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const toasts = useToasts();
  const toastsRef = useRef(toasts);
  toastsRef.current = toasts;
  const latest = useRef(props);
  latest.current = props;

  const [suggest, setSuggest] = useState<(SuggestState & Anchor) | null>(null);
  const [dismissedFrom, setDismissedFrom] = useState<number | null>(null);
  const [popover, setPopover] = useState<PopoverState | null>(null);
  const [hover, setHover] = useState<HoverState | null>(null);
  const keys = useRef<SuggestKeyHandler["current"]>(null);
  const suggestRef = useRef(suggest);
  suggestRef.current = suggest;
  const dismissedRef = useRef(dismissedFrom);
  dismissedRef.current = dismissedFrom;

  /** Координаты относительно обёртки редактора: подсказки прокручиваются вместе с текстом. */
  const relative = useCallback((rect: { left: number; bottom: number }): Anchor => {
    const box = wrapperRef.current?.getBoundingClientRect();
    return { left: rect.left - (box?.left ?? 0), top: rect.bottom - (box?.top ?? 0) + 6 };
  }, []);
  const relativeRef = useRef(relative);
  relativeRef.current = relative;

  // Хозяин плагина срока живёт всё время; свежие значения читает через ref.
  const host = useMemo<DueHost>(
    () => ({
      onSuggest: (state) => {
        const view = viewRef.current;
        if (!state || !view) {
          setSuggest(null);
          setDismissedFrom(null);
          return;
        }
        setSuggest({ ...state, ...relativeRef.current(view.coordsAtPos(state.from)) });
        setHover(null);
      },
      onSuggestKey: (event) => {
        const current = suggestRef.current;
        if (!current || dismissedRef.current === current.from) return false;
        return keys.current?.(event) ?? false;
      },
      onOpenChip: (target: ChipTarget) => {
        const rect = target.element.getBoundingClientRect();
        setHover(null);
        setPopover({
          paragraphPos: target.paragraphPos,
          due: target.due,
          ...relativeRef.current(rect),
        });
      },
    }),
    [],
  );

  // biome-ignore lint/correctness/useExhaustiveDependencies: начальные значения читаются один раз, для другого текста меняют `key`
  useEffect(() => {
    const container = wrapperRef.current;
    if (!container) return;
    // У каждого запуска эффекта свой корень: при двойном монтаже в StrictMode два редактора
    // не делят один элемент, а лишний уничтожается.
    const root = document.createElement("div");
    root.className = "verstak-editor-root";
    container.prepend(root);
    let disposed = false;
    let baseline = initialValue;
    const crepe: CrepeBuilder = createEditor({
      root,
      initialValue,
      placeholder,
      label,
      host,
      onDocChanged: () => {
        if (disposed) return;
        const markdown = crepe.getMarkdown();
        if (sameText(markdown, baseline)) return;
        baseline = markdown;
        latest.current.onChange(markdown);
      },
    });
    const ready = crepe.create().then(
      (editor) => {
        if (disposed) return;
        const view = editor.ctx.get(editorViewCtx);
        viewRef.current = view;
        if (autoFocus) {
          view.dispatch(view.state.tr.setSelection(Selection.atEnd(view.state.doc)));
          view.focus();
        }
      },
      (error: unknown) => {
        console.error("Не удалось открыть редактор", error);
      },
    );
    return () => {
      disposed = true;
      viewRef.current = null;
      root.remove();
      void ready.then(() => crepe.destroy()).catch(() => undefined);
    };
    // Начальный текст читается один раз: чтобы загрузить другой, меняют `key`.
  }, []);

  // Ссылка никогда не уводит окно приложения: разрешённые схемы открывает система.
  useEffect(() => {
    const container = wrapperRef.current;
    if (!container) return;
    const onLink = (event: MouseEvent) => {
      const link = event.target instanceof Element ? event.target.closest("a[href]") : null;
      if (!link) return;
      event.preventDefault();
      // В тексте простой клик ставит курсор; открывают Cmd/Ctrl+клик и средняя кнопка.
      // Ссылка во всплывающей подсказке для того и нужна — открывается обычным кликом.
      const opens =
        link.closest(".milkdown-link-preview") !== null ||
        event.button === 1 ||
        event.metaKey ||
        event.ctrlKey;
      const url = externalUrl(link.getAttribute("href"));
      if (!opens || !url) return;
      api.openExternal(url).catch((error: unknown) => {
        toastsRef.current.fail(error, "Не удалось открыть ссылку.");
      });
    };
    container.addEventListener("click", onLink, true);
    container.addEventListener("auxclick", onLink, true);
    return () => {
      container.removeEventListener("click", onLink, true);
      container.removeEventListener("auxclick", onLink, true);
    };
  }, []);

  const closePopover = useCallback(() => {
    setPopover(null);
    viewRef.current?.focus();
  }, []);

  const onMouseMove = (event: React.MouseEvent) => {
    const view = viewRef.current;
    if (!view || popover || suggest) return;
    const target = event.target as Element;
    if (target.closest(".due-hover-button")) return;
    const paragraph = checklistItemAtElement(view, target);
    if (!paragraph || chipOf(paragraph)) {
      setHover((current) => (current ? null : current));
      return;
    }
    if (hover?.paragraphPos === paragraph.pos) return;
    const element = view.nodeDOM(paragraph.itemPos);
    if (!(element instanceof HTMLElement)) return;
    const rect = element.getBoundingClientRect();
    const box = wrapperRef.current?.getBoundingClientRect();
    setHover({
      paragraphPos: paragraph.pos,
      left: rect.right - (box?.left ?? 0),
      top: rect.top - (box?.top ?? 0),
    });
  };

  const visibleSuggest = suggest && dismissedFrom !== suggest.from ? suggest : null;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: мышь только показывает кнопку «Срок»; всё доступно и с клавиатуры (`@`)
    <div
      ref={wrapperRef}
      className="verstak-editor"
      onMouseMove={onMouseMove}
      onMouseLeave={() => setHover(null)}
    >
      {visibleSuggest && (
        <DueSuggest
          query={visibleSuggest.query}
          left={visibleSuggest.left}
          top={visibleSuggest.top}
          keys={keys}
          onClose={() => setDismissedFrom(visibleSuggest.from)}
          onPick={(due) => {
            const view = viewRef.current;
            if (view) applySuggestion(view, visibleSuggest, due);
          }}
        />
      )}
      {hover && !popover && !visibleSuggest && (
        <button
          type="button"
          className="due-hover-button"
          style={{ left: hover.left, top: hover.top }}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => {
            setPopover({
              paragraphPos: hover.paragraphPos,
              due: null,
              left: Math.max(hover.left - 260, 0),
              top: hover.top + 30,
            });
            setHover(null);
          }}
        >
          Срок
        </button>
      )}
      {popover && (
        <DuePopover
          due={popover.due}
          left={popover.left}
          top={popover.top}
          onClose={closePopover}
          onChange={(due) => {
            const view = viewRef.current;
            if (!view) return;
            setDue(view, popover.paragraphPos, due);
            setPopover((current) => (current ? { ...current, due } : current));
          }}
          onRemove={() => {
            const view = viewRef.current;
            if (view) setDue(view, popover.paragraphPos, null);
            closePopover();
          }}
        />
      )}
    </div>
  );
}
