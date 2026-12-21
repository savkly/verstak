import { defaultValueCtx, Editor, editorViewCtx, preserveSourceCtx } from "@milkdown/kit/core";
import { commonmark } from "@milkdown/kit/preset/commonmark";
import { gfm } from "@milkdown/kit/preset/gfm";
import { getMarkdown, replaceAll } from "@milkdown/kit/utils";
import { describe, expect, it } from "vitest";
import { configureMarkdown, verstakMarkdownRemark } from "./markdown";

async function withEditor<T>(
  markdown: string,
  preserve: boolean,
  fn: (editor: Editor) => T | Promise<T>,
): Promise<T> {
  const editor = Editor.make()
    .config((ctx) => {
      ctx.set(defaultValueCtx, markdown);
      ctx.set(preserveSourceCtx, preserve);
      configureMarkdown(ctx);
    })
    .use(commonmark)
    .use(gfm)
    .use(verstakMarkdownRemark);
  await editor.create();
  try {
    return await fn(editor);
  } finally {
    await editor.destroy().catch(() => {});
  }
}

/** Открыли и сразу сериализовали, как после первой правки. */
const normalized = (md: string) => withEditor(md, false, (e) => e.action(getMarkdown()));
/** То же с сохранением исходника, как в приложении. */
const preserved = (md: string) => withEditor(md, true, (e) => e.action(getMarkdown()));

/** Правим документ вставкой символа в конец, чтобы заставить сериализатор переписать блок. */
async function touchLast(md: string, text = "x"): Promise<string> {
  return withEditor(md, true, (e) => {
    e.action((ctx) => {
      const view = ctx.get(editorViewCtx);
      let end = 0;
      view.state.doc.descendants((node, pos) => {
        if (node.isTextblock) end = pos + node.nodeSize - 1;
      });
      view.dispatch(view.state.tr.insertText(text, end));
    });
    return e.action(getMarkdown());
  });
}

const samples: Record<string, string> = {
  russian: "# Заголовок\n\nПривет, **мир**! Это _тест_ на русском языке.\n",
  bullets: "- один\n- два\n- три\n",
  ordered: "1. раз\n2. два\n3. три\n",
  tasks: "- [ ] купить хлеб\n- [x] позвонить маме\n",
  nestedTasks: "- [ ] родитель\n  - [x] вложенный\n    - [ ] ещё глубже\n  - [ ] второй\n",
  due: "- [ ] Позвонить Ане @2026-12-25\n- [ ] Встреча @2026-12-25 15:00\n",
  dueDone: "- [x] Готово @2026-12-25 09:30\n",
  code: "```ts\nconst a = 1;\n```\n",
  table: "| Имя | Возраст |\n| --- | ------- |\n| Аня | 30 |\n",
  link: "Смотри [сайт](https://example.com) и <https://example.org>.\n",
  quote: "> цитата\n> на две строки\n",
  hardBreak: "первая строка\\\nвторая строка\n",
  emptyTask: "- [ ]\n- [ ] после\n",
};

describe("markdown: открытие без правок возвращает исходник байт в байт", () => {
  for (const [name, md] of Object.entries(samples)) {
    it(name, async () => {
      expect(await preserved(md)).toBe(md);
    });
  }
});

describe("markdown: нормализованная запись (после правки)", () => {
  it("списки пишутся через дефис", async () => {
    expect(await normalized("* один\n* два\n")).toContain("- один");
  });
  it("чекбоксы", async () => {
    expect(await normalized(samples.tasks as string)).toBe(samples.tasks);
  });
  it("вложенные чекбоксы", async () => {
    expect(await normalized(samples.nestedTasks as string)).toBe(samples.nestedTasks);
  });
  it("срок не экранируется", async () => {
    expect(await normalized(samples.due as string)).toBe(samples.due);
    expect(await normalized(samples.dueDone as string)).toBe(samples.dueDone);
  });
  it("нумерация", async () => {
    expect(await normalized(samples.ordered as string)).toBe(samples.ordered);
  });
  it("код", async () => {
    expect(await normalized(samples.code as string)).toBe(samples.code);
  });
  it("ссылка и русский текст", async () => {
    expect(await normalized("Смотри [сайт](https://example.com).\n")).toBe(
      "Смотри [сайт](https://example.com).\n",
    );
    expect(await normalized(samples.russian as string)).toBe(samples.russian);
  });
  it("жёсткий перенос", async () => {
    expect(await normalized(samples.hardBreak as string)).toBe(samples.hardBreak);
  });
  it("таблица остаётся таблицей", async () => {
    const out = await normalized(samples.table as string);
    expect(out).toMatch(/\| Имя\s+\| Возраст\s+\|/);
    expect(out).toMatch(/\| Аня\s+\| 30\s+\|/);
  });
  it("пустой пункт чек-листа", async () => {
    const out = await normalized(samples.emptyTask as string);
    expect(out.split("\n")[0]?.trimEnd()).toBe("- [ ]");
    expect(out).toContain("- [ ] после");
  });
});

describe("markdown: правка одного блока не трогает остальные", () => {
  it("срок рядом с правкой не экранируется", async () => {
    const md = "# Т\n\n- [ ] Позвонить Ане @2026-12-25 15:00\n- [x] Готово @2026-12-24\n";
    const out = await touchLast(md);
    expect(out).toContain("- [ ] Позвонить Ане @2026-12-25 15:00");
    expect(out).toContain("- [x] Готово @2026-12-24x");
  });
  it("незнакомый маркер и пустые строки сохраняются", async () => {
    const md = "* a\n* b\n\n\nабзац\n";
    const out = await touchLast(md);
    expect(out).toBe("* a\n* b\n\nабзацx\n");
  });
});

describe("markdown: пустой пункт, созданный в редакторе", () => {
  it("стирание текста пункта", async () => {
    const out = await withEditor("- [ ] a\n- [ ] b\n", true, (e) => {
      e.action((ctx) => {
        const view = ctx.get(editorViewCtx);
        let last = 0;
        let size = 0;
        view.state.doc.descendants((node, pos) => {
          if (node.isTextblock) {
            last = pos + 1;
            size = node.content.size;
          }
        });
        view.dispatch(view.state.tr.delete(last, last + size));
      });
      return e.action(getMarkdown());
    });
    expect(out).toBe("- [ ] a\n- [ ]\n");
    expect(await preserved(out)).toBe(out);
    expect(await normalized(out)).toBe(out);
  });
});

describe("markdown: подмена текста", () => {
  it("replaceAll заменяет документ", async () => {
    const out = await withEditor("старый\n", true, (e) => {
      e.action(replaceAll("- [ ] новый @2026-12-25\n"));
      return e.action(getMarkdown());
    });
    expect(out).toContain("- [ ] новый @2026-12-25");
  });
});
