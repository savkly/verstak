import type { Template, TemplateChoice } from "../api";

/** Значение `<select>` выбора шаблона: `default`, `empty` или `t:<id>`. */
export function choiceFromValue(value: string): TemplateChoice {
  if (value === "empty") return { kind: "empty" };
  if (value.startsWith("t:")) return { kind: "template", id: Number(value.slice(2)) };
  return { kind: "default" };
}

/** Если выбранного шаблона больше нет (удалили), возвращаемся к «по умолчанию». */
export function validChoiceValue(value: string, templates: Template[]): string {
  return value.startsWith("t:") && !templates.some((t) => `t:${t.id}` === value)
    ? "default"
    : value;
}
