import { CrepeBuilder } from "@milkdown/crepe/builder";
import { blockEdit } from "@milkdown/crepe/feature/block-edit";
import { codeMirror } from "@milkdown/crepe/feature/code-mirror";
import { cursor } from "@milkdown/crepe/feature/cursor";
import { linkTooltip } from "@milkdown/crepe/feature/link-tooltip";
import { listItem } from "@milkdown/crepe/feature/list-item";
import { placeholder } from "@milkdown/crepe/feature/placeholder";
import { table } from "@milkdown/crepe/feature/table";
import { toolbar } from "@milkdown/crepe/feature/toolbar";
import { Plugin } from "@milkdown/kit/prose/state";
import { $prose } from "@milkdown/kit/utils";
import { createCheckboxA11yPlugin } from "./checkboxA11y";
import { codeLanguages, codeTheme } from "./codeLanguages";
import { createDuePlugin, type DueHost } from "./due/plugin";
import { ruLocale } from "./locale";
import { configureMarkdown, verstakMarkdownRemark } from "./markdown";

const UNCHECKED = `<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><rect class="box" x="3.5" y="3.5" width="13" height="13" rx="4"/></svg>`;
const CHECKED = `<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><rect class="box" x="3.5" y="3.5" width="13" height="13" rx="4"/><path class="tick" d="M7 10.3l2.2 2.2L13.2 7.8"/></svg>`;
const BULLET = `<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="2.5"/></svg>`;

export interface CreateEditorOptions {
  root: HTMLElement;
  initialValue: string;
  placeholder: string;
  label: string;
  host: DueHost;
  /** Документ изменился (не при открытии). */
  onDocChanged: () => void;
}

/**
 * Собирает редактор из нужных частей Crepe. Не `Crepe` целиком: LaTeX, картинки, ИИ и MDX
 * не нужны, и их код не попадает в сборку.
 */
export function createEditor(options: CreateEditorOptions): CrepeBuilder {
  const crepe = new CrepeBuilder({
    root: options.root,
    defaultValue: options.initialValue,
    preserveSource: true,
    ariaLabel: options.label,
    locale: ruLocale,
    // Выключаем то, чего в «Верстаке» нет: картинки, формулы, HTML, сноски.
    exclude: ["Image", "Html", "Footnote"],
  });

  crepe
    .addFeature(listItem, {
      bulletIcon: BULLET,
      checkBoxCheckedIcon: CHECKED,
      checkBoxUncheckedIcon: UNCHECKED,
    })
    .addFeature(cursor, { virtual: false })
    .addFeature(placeholder, { mode: "doc", text: options.placeholder })
    .addFeature(blockEdit, { textGroup: { h4: null, h5: null, h6: null } })
    .addFeature(toolbar)
    .addFeature(linkTooltip)
    .addFeature(table)
    .addFeature(codeMirror, {
      languages: codeLanguages,
      theme: codeTheme,
      searchPlaceholder: ruLocale["code.searchLanguage"] ?? "",
    });

  const changed = $prose(
    () =>
      new Plugin({
        view: () => ({
          update: (view, previous) => {
            if (!previous.doc.eq(view.state.doc)) options.onDocChanged();
          },
        }),
      }),
  );

  crepe.editor
    .config(configureMarkdown)
    .use(verstakMarkdownRemark)
    .use($prose(() => createDuePlugin(options.host)))
    .use($prose(() => createCheckboxA11yPlugin()))
    .use(changed);

  return crepe;
}
