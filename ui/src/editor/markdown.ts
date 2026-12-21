import { remarkStringifyOptionsCtx } from "@milkdown/kit/core";
import type { Ctx } from "@milkdown/kit/ctx";
import { remarkMarker } from "@milkdown/kit/preset/commonmark";
import { $remark } from "@milkdown/kit/utils";
import { defaultHandlers, type Handle } from "mdast-util-to-markdown";

/**
 * Настройки записи markdown: списки через `-`, нумерация `1.`, код в ``` — одинаково для
 * всех блоков, которые пользователь правит. Нетронутые блоки сохраняются как были
 * (`preserveSource`), так что чужой markdown байт в байт переписывается только при правке.
 */
export function configureMarkdown(ctx: Ctx): void {
  ctx.update(remarkStringifyOptionsCtx, (prev) => ({
    ...prev,
    bullet: "-" as const,
    bulletOther: "*" as const,
    bulletOrdered: "." as const,
    listItemIndent: "one" as const,
    rule: "-" as const,
    fence: "`" as const,
    fences: true,
    incrementListMarker: true,
  }));
  // Маркер списка не наследуем от исходного текста: переписанный блок всегда пишется через «-».
  ctx.set(remarkMarker.options.key, { list: false });
}

interface Node {
  type: string;
  value?: string | undefined;
  checked?: boolean | null | undefined;
  children?: Node[] | undefined;
}

const PLACEHOLDER = /^<br\s*\/?\s*>$/i;
const BARE_CHECKBOX = /^\[([ xX])\]$/;

const isEmptyParagraph = (node: Node): boolean =>
  node.type === "paragraph" &&
  (node.children === undefined ||
    node.children.length === 0 ||
    (node.children.length === 1 &&
      node.children[0]?.type === "html" &&
      PLACEHOLDER.test(node.children[0].value?.trim() ?? "")));

/** Разбор: голый `- [ ]` без текста GFM считает обычным текстом — делаем из него пустой чекбокс. */
function fixBareCheckboxes(node: Node): void {
  for (const child of node.children ?? []) {
    if (child.type === "listItem" && child.checked == null) {
      const paragraph = child.children?.[0];
      const text = paragraph?.children;
      if (
        paragraph?.type === "paragraph" &&
        child.children?.length === 1 &&
        text?.length === 1 &&
        text[0]?.type === "text"
      ) {
        const match = BARE_CHECKBOX.exec(text[0].value ?? "");
        if (match) {
          child.checked = match[1] !== " ";
          paragraph.children = [];
        }
      }
    }
    fixBareCheckboxes(child);
  }
}

/**
 * Запись: пустой абзац Milkdown пишет как `<br />`, чтобы он пережил перезагрузку. В задачах это
 * мусор: `- [ ] <br />`. Пустой пункт чек-листа пишем как `- [ ]`, пустой абзац вне чек-листа —
 * как пустую строку.
 */
function emptyParagraphHandler(previous: Handle): Handle {
  return (node, parent, state, info) => {
    const paragraph = node as unknown as Node;
    if (!isEmptyParagraph(paragraph)) return previous(node, parent, state, info);
    const item = parent as unknown as Node | undefined;
    if (item?.type === "listItem" && typeof item.checked === "boolean") {
      return item.checked ? "[x]" : "[ ]";
    }
    return "";
  };
}

interface ToMarkdownExtension {
  handlers?: Record<string, Handle>;
  extensions?: ToMarkdownExtension[];
}

/** Последний обработчик абзаца среди расширений (расширения могут быть вложены, как у remark-gfm). */
function lastParagraphHandler(extensions: ToMarkdownExtension[]): Handle | undefined {
  for (const extension of [...extensions].reverse()) {
    const nested = extension.extensions && lastParagraphHandler(extension.extensions);
    if (nested) return nested;
    if (extension.handlers?.paragraph) return extension.handlers.paragraph;
  }
  return undefined;
}

export const verstakMarkdownRemark = $remark("verstakMarkdown", () => {
  return function () {
    const data = this.data() as { toMarkdownExtensions?: ToMarkdownExtension[] };
    const extensions = data.toMarkdownExtensions ?? [];
    data.toMarkdownExtensions = extensions;
    const previous = lastParagraphHandler(extensions) ?? defaultHandlers.paragraph;
    extensions.push({ handlers: { paragraph: emptyParagraphHandler(previous) } });
    return (tree: Node) => {
      fixBareCheckboxes(tree);
    };
  };
});
