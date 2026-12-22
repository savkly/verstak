/**
 * Чекбоксы Crepe — картинки в `contenteditable=false`, для VoiceOver и клавиатуры их нет.
 * Разметку Crepe менять нельзя (она перерисовывается Vue), поэтому после каждого обновления
 * редактора навешиваем на обёртку роль, состояние, подпись и клавиши. Состояние берём из
 * документа, а не из DOM.
 */
import { Plugin } from "@milkdown/kit/prose/state";
import type { EditorView } from "@milkdown/kit/prose/view";
import { findChecklistParagraphs } from "./due/plugin";

function toggle(view: EditorView, itemPos: number): void {
  const item = view.state.doc.nodeAt(itemPos);
  if (!item || typeof item.attrs.checked !== "boolean") return;
  view.dispatch(view.state.tr.setNodeAttribute(itemPos, "checked", !item.attrs.checked));
}

const wired = new WeakSet<Element>();

function sync(view: EditorView): void {
  for (const paragraph of findChecklistParagraphs(view.state.doc)) {
    const block = view.nodeDOM(paragraph.itemPos);
    if (!(block instanceof HTMLElement)) continue;
    const box = block.querySelector<HTMLElement>(":scope > li > .label-wrapper");
    if (!box) continue;
    const text = paragraph.node.textContent.trim();
    box.setAttribute("role", "checkbox");
    box.setAttribute("aria-checked", String(paragraph.done));
    box.setAttribute("aria-label", text ? `Выполнено: ${text}` : "Выполнено");
    box.tabIndex = 0;
    if (!wired.has(box)) {
      wired.add(box);
      box.addEventListener("keydown", (event) => {
        if (event.key !== " " && event.key !== "Enter") return;
        event.preventDefault();
        event.stopPropagation();
        const current = findChecklistParagraphs(view.state.doc).find(
          (p) => view.nodeDOM(p.itemPos) === block,
        );
        if (current) toggle(view, current.itemPos);
      });
    }
  }
}

export function createCheckboxA11yPlugin(): Plugin {
  return new Plugin({
    props: {
      // Cmd+Enter (Ctrl+Enter) в пункте переключает галочку.
      handleKeyDown: (view, event) => {
        if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey) || event.shiftKey) {
          return false;
        }
        const { $from } = view.state.selection;
        for (let depth = $from.depth; depth > 0; depth--) {
          const node = $from.node(depth);
          if (node.type.name === "list_item" && typeof node.attrs.checked === "boolean") {
            toggle(view, $from.before(depth));
            return true;
          }
        }
        return false;
      },
    },
    view: (view) => {
      sync(view);
      return { update: (updated) => sync(updated) };
    },
  });
}
