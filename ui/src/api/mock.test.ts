import { describe, expect, it } from "vitest";
import { createMockApi } from "./mock";

const NOW = new Date(2026, 11, 21, 12, 0);
const make = () => createMockApi({ now: () => NOW, calendar: "granted" });

describe("mock api", () => {
  it("считает чекбоксы и ближайший срок из markdown", async () => {
    const api = make();
    const view = await api.boardView(1);
    const card = view.columns.flatMap((c) => c.cards).find((c) => c.title.includes("квартальный"));
    expect(card).toMatchObject({ items_total: 5, items_done: 2, next_due: "2026-12-19" });
  });

  it("возвращает копии, а не внутреннее состояние", async () => {
    const api = make();
    const first = await api.task(1);
    first.title = "испорчено";
    expect((await api.task(1)).title).not.toBe("испорчено");
  });

  it("отклоняет устаревшую ревизию как conflict и не растит её без изменений", async () => {
    const api = make();
    const task = await api.task(1);
    const same = await api.updateTask(1, { title: task.title }, task.revision);
    expect(same.revision).toBe(task.revision);
    const saved = await api.updateTask(1, { title: "Новое" }, task.revision);
    expect(saved.revision).toBe(task.revision + 1);
    await expect(api.updateTask(1, { title: "Ещё" }, task.revision)).rejects.toMatchObject({
      kind: "conflict",
    });
  });

  it("создаёт задачу по шаблону по умолчанию с подстановками", async () => {
    const api = make();
    const task = await api.createTask(1, "Новая идея", { kind: "default" });
    expect(task.body).toContain("Создано 2026-12-21 на доске «Работа».");
    const empty = await api.createTask(1, "Пустая", { kind: "empty" });
    expect(empty.body).toBe("");
    const meeting = await api.createTask(1, "Созвон", { kind: "template", id: 2 });
    expect(meeting.body).toContain("@2026-12-22");
  });

  it("подставляет поля встречи", async () => {
    const api = make();
    const [entry] = (await api.events(7)).filter(
      (e) => e.event.title === "Ревью квартального плана",
    );
    if (!entry) throw new Error("нет встречи");
    const task = await api.createTaskFromEvent(1, entry.event, { kind: "template", id: 2 });
    expect(task.body).toContain("Ольга Смирнова, Алексей Фролов");
    expect(task.event_key).toBe(entry.event.key);
    const again = (await api.events(7)).find((e) => e.event.key === entry.event.key);
    expect(again?.task_id).toBe(task.id);
  });

  it("понимает сроки: ISO, слова и время", async () => {
    const api = make();
    expect(await api.parseDue("2026-12-25")).toBe("2026-12-25");
    expect(await api.parseDue("завтра 15:00")).toBe("2026-12-22 15:00");
    expect(await api.parseDue("послезавтра")).toBe("2026-12-23");
    expect(await api.parseDue("сегодня в 9")).toBe("2026-12-21 09:00");
    expect(await api.parseDue("в 18:30")).toBe("2026-12-21 18:30");
    expect(await api.parseDue("когда-нибудь")).toBeNull();
    expect(await api.parseDue("2026-02-31")).toBeNull();
  });

  it("понимает дни недели, «через…», «вчера» и даты словами", async () => {
    const api = make(); // 2026-12-21 — понедельник
    expect(await api.parseDue("вчера")).toBe("2026-12-20");
    expect(await api.parseDue("пт")).toBe("2026-12-25");
    expect(await api.parseDue("в пятницу 10:00")).toBe("2026-12-25 10:00");
    expect(await api.parseDue("понедельник")).toBe("2026-12-28");
    expect(await api.parseDue("через неделю")).toBe("2026-12-28");
    expect(await api.parseDue("через 3 дня")).toBe("2026-12-24");
    expect(await api.parseDue("25 декабря")).toBe("2026-12-25");
    expect(await api.parseDue("25 дек в 15")).toBe("2026-12-25 15:00");
    expect(await api.parseDue("25.12")).toBe("2026-12-25");
    expect(await api.parseDue("5 января")).toBe("2027-01-05");
    expect(await api.parseDue("25.12.2027 9:05")).toBe("2027-12-25 09:05");
    expect(await api.parseDue("31 февраля")).toBeNull();
    expect(await api.parseDue("5 пудов")).toBeNull();
  });

  it("переводит «@завтра в конце чекбокса в формат хранения", async () => {
    const api = make();
    const task = await api.createTask(2, "Срок", { kind: "empty" });
    const saved = await api.updateTask(task.id, { body: "- [ ] Позвонить @завтра 15:00\n" }, 1);
    expect(saved.body).toBe("- [ ] Позвонить @2026-12-22 15:00\n");
  });

  it("галочка меняет markdown и повышает ревизию", async () => {
    const api = make();
    const agenda = await api.agenda(0);
    const item = agenda.find((a) => a.text.startsWith("Показать черновик"));
    if (!item) throw new Error("нет пункта");
    const before = await api.task(item.task_id);
    const after = await api.setItemDone(item.item_id, true);
    expect(after.revision).toBe(before.revision + 1);
    expect(after.body).toContain("- [x] Показать черновик Ольге @2026-12-21 15:00");
    expect((await api.agenda(0)).some((a) => a.item_id === item.item_id)).toBe(false);
  });

  it("agenda: просроченное и сегодняшнее по порядку, без завершающих колонок", async () => {
    const dues = (await make().agenda(0)).map((a) => a.due);
    // В пределах дня срок без времени идёт после сроков со временем.
    expect(dues).toEqual([
      "2026-12-16",
      "2026-12-19",
      "2026-12-20 09:30",
      "2026-12-21 15:00",
      "2026-12-21",
    ]);
  });

  it("moveTask переставляет внутри колонки и между колонками", async () => {
    const api = make();
    await api.moveTask(1, 2, 0);
    const view = await api.boardView(1);
    expect(view.columns[1]?.cards[0]?.id).toBe(1);
    expect(view.columns[0]?.cards.map((c) => c.id)).toEqual([2, 3]);
  });

  it("не удаляет непустую и последнюю колонки", async () => {
    const api = make();
    await expect(api.deleteColumn(1)).rejects.toMatchObject({ kind: "invalid" });
    const board = await api.createBoard("Одна", [{ name: "Всё", is_done: false }]);
    const view = await api.boardView(board.id);
    await expect(api.deleteColumn(view.columns[0]?.column.id ?? 0)).rejects.toMatchObject({
      kind: "invalid",
    });
  });

  it("новый шаблон по умолчанию снимает признак с прежнего", async () => {
    const api = make();
    await api.createTemplate({ board_id: 1, name: "Новый", body: "", is_default: true });
    const list = await api.templates(1);
    expect(list.filter((t) => t.is_default).map((t) => t.name)).toEqual(["Новый"]);
  });

  it("без доступа к календарю события отклоняются с kind=access", async () => {
    const api = createMockApi({ now: () => NOW, calendar: "denied" });
    await expect(api.events(7)).rejects.toMatchObject({ kind: "access" });
  });

  it("сообщает подписчикам об изменении и отписывает", () => {
    const api = make();
    let calls = 0;
    const off = api.onStoreChanged(() => {
      calls += 1;
    });
    api.emitChange();
    off();
    api.emitChange();
    expect(calls).toBe(1);
  });
});
