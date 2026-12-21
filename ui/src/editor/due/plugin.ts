/**
 * Срок в редакторе. Markdown остаётся обычным текстом `@2026-12-25 15:00` в конце пункта
 * чек-листа; здесь он только рисуется «чипом» (декорациями) и редактируется предсказуемо:
 * курсор не заходит внутрь срока, Backspace сразу после чипа убирает срок целиком.
 */
import type { Node as PmNode } from "@milkdown/kit/prose/model";
import {
  type EditorState,
  Plugin,
  PluginKey,
  TextSelection,
  type Transaction,
} from "@milkdown/kit/prose/state";
import { Decoration, DecorationSet, type EditorView } from "@milkdown/kit/prose/view";
import type { Due } from "../../api";
import { dueFullLabel, dueLabel, dueToken, isOverdue, matchDueTail } from "./format";

/** Абзац пункта чек-листа, в котором может стоять срок. */
export interface ChecklistParagraph {
  /** Позиция перед абзацем. */
  pos: number;
  node: PmNode;
  done: boolean;
  /** Позиция перед `list_item`. */
  itemPos: number;
}

/** Срок, найденный в пункте. Позиции — в документе. */
export interface Chip {
  paragraph: ChecklistParagraph;
  due: Due;
  /** Позиция `@`. */
  from: number;
  /** Позиция за последним символом срока. */
  to: number;
  /** Начало «области чипа» для курсора: вместе с пробелом перед `@`. */
  zoneFrom: number;
}

export interface SuggestState {
  paragraphPos: number;
  /** Позиция `@`. */
  from: number;
  /** Позиция курсора. */
  to: number;
  /** Текст после `@` до курсора. */
  query: string;
}

export interface ChipTarget {
  paragraphPos: number;
  due: Due;
  element: HTMLElement;
}

/** Связь плагина с интерфейсом вокруг редактора. */
export interface DueHost {
  onSuggest(state: SuggestState | null): void;
  /** Нажатие клавиши при открытой подсказке; `true` — клавишу забрали. */
  onSuggestKey(event: KeyboardEvent): boolean;
  onOpenChip(target: ChipTarget): void;
}

interface DuePluginState {
  chips: Chip[];
  decorations: DecorationSet;
}

export const dueKey = new PluginKey<DuePluginState>("verstak-due");
const REFRESH = "verstak-due-refresh";

const LEAF = "\ufffc";

function paragraphText(node: PmNode): string {
  return node.textBetween(0, node.content.size, undefined, LEAF);
}

/** Первый абзац пункта чек-листа (с чекбоксом) — единственное место, где срок что-то значит. */
function checklistParagraphAt(itemPos: number, item: PmNode): ChecklistParagraph | null {
  if (item.type.name !== "list_item" || typeof item.attrs.checked !== "boolean") return null;
  const first = item.firstChild;
  if (first?.type.name !== "paragraph") return null;
  return { pos: itemPos + 1, node: first, done: item.attrs.checked === true, itemPos };
}

export function findChecklistParagraphs(doc: PmNode): ChecklistParagraph[] {
  const result: ChecklistParagraph[] = [];
  doc.descendants((node, pos) => {
    const found = checklistParagraphAt(pos, node);
    if (found) result.push(found);
    return true;
  });
  return result;
}

/** Абзац чек-листа, внутри которого лежит позиция. */
export function checklistParagraphAtPos(doc: PmNode, pos: number): ChecklistParagraph | null {
  const $pos = doc.resolve(pos);
  for (let depth = $pos.depth; depth > 0; depth--) {
    if ($pos.node(depth).type.name === "list_item") {
      const found = checklistParagraphAt($pos.before(depth), $pos.node(depth));
      if (found && $pos.depth >= depth + 1 && $pos.node(depth + 1) === found.node) return found;
      return null;
    }
  }
  return null;
}

export function chipOf(paragraph: ChecklistParagraph): Chip | null {
  const text = paragraphText(paragraph.node);
  const match = matchDueTail(text);
  if (!match) return null;
  const base = paragraph.pos + 1;
  const from = base + match.start;
  const hasSpace = match.start > 0 && /\s/.test(text.charAt(match.start - 1));
  return {
    paragraph,
    due: match.due,
    from,
    to: base + match.end,
    zoneFrom: hasSpace ? from - 1 : from,
  };
}

function computeChips(doc: PmNode): Chip[] {
  const chips: Chip[] = [];
  for (const paragraph of findChecklistParagraphs(doc)) {
    const chip = chipOf(paragraph);
    if (chip) chips.push(chip);
  }
  return chips;
}

function chipElement(
  chip: Chip,
  getPos: () => number | undefined,
  view: EditorView,
  host: DueHost,
  now: Date,
): HTMLElement {
  const overdue = !chip.paragraph.done && isOverdue(chip.due, now);
  const el = document.createElement("span");
  el.className = "due-chip";
  if (overdue) el.classList.add("due-chip-late");
  if (chip.paragraph.done) el.classList.add("due-chip-done");
  el.contentEditable = "false";
  el.setAttribute("role", "button");
  el.tabIndex = -1;
  el.title = dueFullLabel(chip.due);
  el.setAttribute("aria-label", `Срок: ${dueFullLabel(chip.due)}${overdue ? ", просрочено" : ""}`);
  el.textContent = dueLabel(chip.due, now);
  el.addEventListener("mousedown", (event) => event.preventDefault());
  el.addEventListener("click", (event) => {
    event.preventDefault();
    const pos = getPos();
    if (pos === undefined) return;
    const paragraph = checklistParagraphAtPos(view.state.doc, pos);
    if (!paragraph) return;
    host.onOpenChip({ paragraphPos: paragraph.pos, due: chip.due, element: el });
  });
  return el;
}

function buildDecorations(doc: PmNode, chips: Chip[], host: DueHost, now: Date): DecorationSet {
  const decorations: Decoration[] = [];
  for (const chip of chips) {
    const label = dueLabel(chip.due, now);
    const overdue = !chip.paragraph.done && isOverdue(chip.due, now);
    decorations.push(Decoration.inline(chip.from, chip.to, { class: "due-raw" }));
    decorations.push(
      Decoration.widget(chip.to, (view, getPos) => chipElement(chip, getPos, view, host, now), {
        side: -1,
        key: `due:${chip.due}:${label}:${overdue}:${chip.paragraph.done}`,
        stopEvent: () => true,
        ignoreSelection: true,
      }),
    );
  }
  return DecorationSet.create(doc, decorations);
}

/** Изменение абзаца: выставить, заменить или убрать срок в конце пункта. */
export function dueChange(tr: Transaction, paragraphPos: number, due: Due | null): Transaction {
  const node = tr.doc.nodeAt(paragraphPos);
  if (node?.type.name !== "paragraph") return tr;
  const base = paragraphPos + 1;
  const text = paragraphText(node);
  const match = matchDueTail(text);
  const end = base + node.content.size;
  if (due === null) {
    if (!match) return tr;
    let from = base + match.start;
    if (match.start > 0 && /\s/.test(text.charAt(match.start - 1))) from -= 1;
    tr.delete(from, end);
    return tr.setSelection(TextSelection.create(tr.doc, Math.min(from, tr.doc.content.size)));
  }
  const token = dueToken(due);
  if (match) {
    tr.insertText(token, base + match.start, end);
  } else {
    const needsSpace = text.length > 0 && !/\s$/.test(text);
    tr.insertText(`${needsSpace ? " " : ""}${token}`, end);
  }
  const newEnd = tr.mapping.map(end, 1);
  return tr.setSelection(
    TextSelection.create(tr.doc, Math.min(newEnd, paragraphEnd(tr.doc, paragraphPos))),
  );
}

function paragraphEnd(doc: PmNode, paragraphPos: number): number {
  const node = doc.nodeAt(paragraphPos);
  return paragraphPos + 1 + (node?.content.size ?? 0);
}

/** Ставит срок пункту (`null` — убирает). Возвращает, получилось ли. */
export function setDue(view: EditorView, paragraphPos: number, due: Due | null): boolean {
  const tr = dueChange(view.state.tr, paragraphPos, due);
  if (!tr.docChanged) return false;
  view.dispatch(tr.scrollIntoView());
  return true;
}

/** Подставляет срок вместо набранного «@запрос» и ставит его в конец пункта. */
export function applySuggestion(view: EditorView, suggest: SuggestState, due: Due): void {
  const tr = view.state.tr.delete(suggest.from, suggest.to);
  const paragraphPos = tr.mapping.map(suggest.paragraphPos, -1);
  dueChange(tr, paragraphPos, due);
  view.dispatch(tr.scrollIntoView());
  view.focus();
}

/** Пункт чек-листа под DOM-элементом (для кнопки «Срок» при наведении). */
export function checklistItemAtElement(
  view: EditorView,
  element: Element,
): ChecklistParagraph | null {
  const block = element.closest(".milkdown-list-item-block");
  if (!block) return null;
  for (const paragraph of findChecklistParagraphs(view.state.doc)) {
    if (view.nodeDOM(paragraph.itemPos) === block) return paragraph;
  }
  return null;
}

const SUGGEST = /(?:^|\s)@([^@\n]{0,40})$/;

function suggestAt(state: EditorState): SuggestState | null {
  const { selection } = state;
  if (!selection.empty) return null;
  const paragraph = checklistParagraphAtPos(state.doc, selection.from);
  if (!paragraph) return null;
  const base = paragraph.pos + 1;
  if (selection.from < base || selection.from > base + paragraph.node.content.size) return null;
  const before = paragraph.node.textBetween(0, selection.from - base, undefined, LEAF);
  const match = SUGGEST.exec(before);
  if (!match) return null;
  const query = match[1] ?? "";
  // «@» внутри уже готового срока подсказку не открывает.
  if (matchDueTail(before)) return null;
  return {
    paragraphPos: paragraph.pos,
    from: selection.from - query.length - 1,
    to: selection.from,
    query,
  };
}

function sameSuggest(a: SuggestState | null, b: SuggestState | null): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return (
    a.from === b.from && a.to === b.to && a.query === b.query && a.paragraphPos === b.paragraphPos
  );
}

export function createDuePlugin(host: DueHost): Plugin<DuePluginState> {
  let lastSuggest: SuggestState | null = null;
  let timer: number | undefined;

  return new Plugin<DuePluginState>({
    key: dueKey,
    state: {
      init: (_config, state) => {
        const chips = computeChips(state.doc);
        return { chips, decorations: buildDecorations(state.doc, chips, host, new Date()) };
      },
      apply: (tr, value, _old, state) => {
        if (!tr.docChanged && !tr.getMeta(REFRESH)) return value;
        const chips = computeChips(state.doc);
        return { chips, decorations: buildDecorations(state.doc, chips, host, new Date()) };
      },
    },
    props: {
      decorations: (state) => dueKey.getState(state)?.decorations ?? null,
      handleDOMEvents: {
        blur: () => {
          if (lastSuggest) {
            lastSuggest = null;
            host.onSuggest(null);
          }
          return false;
        },
      },
      handleKeyDown: (view, event) => {
        if (lastSuggest && host.onSuggestKey(event)) return true;
        if (event.metaKey || event.ctrlKey || event.altKey) return false;
        const { selection } = view.state;
        if (!selection.empty) return false;
        const chips = dueKey.getState(view.state)?.chips ?? [];
        const head = selection.head;
        if (event.key === "Backspace" || event.key === "ArrowLeft") {
          if (event.shiftKey) return false;
          const chip = chips.find((c) => c.to === head);
          if (!chip) return false;
          if (event.key === "Backspace") {
            view.dispatch(view.state.tr.delete(chip.zoneFrom, chip.to).scrollIntoView());
          } else {
            view.dispatch(
              view.state.tr.setSelection(TextSelection.create(view.state.doc, chip.zoneFrom)),
            );
          }
          return true;
        }
        if (event.key === "Delete" || event.key === "ArrowRight") {
          if (event.shiftKey) return false;
          const chip = chips.find((c) => c.zoneFrom === head);
          if (!chip) return false;
          if (event.key === "Delete") {
            view.dispatch(view.state.tr.delete(chip.zoneFrom, chip.to).scrollIntoView());
          } else {
            view.dispatch(
              view.state.tr.setSelection(TextSelection.create(view.state.doc, chip.to)),
            );
          }
          return true;
        }
        return false;
      },
    },
    // Курсор никогда не стоит внутри скрытого текста срока: ближайшая граница чипа.
    appendTransaction: (_trs, _old, state) => {
      const { selection } = state;
      if (!(selection instanceof TextSelection) || !selection.empty) return null;
      const chips = dueKey.getState(state)?.chips ?? [];
      const head = selection.head;
      const inside = chips.find((c) => head > c.zoneFrom && head < c.to);
      if (!inside) return null;
      const target = head - inside.zoneFrom < inside.to - head ? inside.zoneFrom : inside.to;
      return state.tr.setSelection(TextSelection.create(state.doc, target));
    },
    view: (view) => {
      // Чипы зависят от «сейчас» (просрочено / «завтра»): обновляем раз в минуту.
      timer = window.setInterval(() => {
        view.dispatch(view.state.tr.setMeta(REFRESH, true).setMeta("addToHistory", false));
      }, 60_000);
      return {
        update: (updated) => {
          const next = updated.hasFocus() ? suggestAt(updated.state) : null;
          if (!sameSuggest(next, lastSuggest)) {
            lastSuggest = next;
            host.onSuggest(next);
          }
        },
        destroy: () => {
          window.clearInterval(timer);
          if (lastSuggest) host.onSuggest(null);
          lastSuggest = null;
        },
      };
    },
  });
}
