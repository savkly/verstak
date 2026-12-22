import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Autosave, type AutosaveState, type SaveOutcome } from "./autosave";

interface Draft {
  title?: string;
  body?: string;
}

interface Deferred {
  draft: Draft;
  base: number;
  resolve: (outcome: SaveOutcome) => void;
  reject: (error: unknown) => void;
}

function setup(revision = 1, extra: { releasedAttempts?: number } = {}) {
  const calls: Deferred[] = [];
  const states: AutosaveState[] = [];
  const abandoned: Draft[] = [];
  const autosave = new Autosave<Draft>(
    {
      save: (draft, base) =>
        new Promise<SaveOutcome>((resolve, reject) => {
          calls.push({ draft, base, resolve, reject });
        }),
      onChange: (state) => states.push(state),
      onAbandoned: (draft) => abandoned.push(draft),
      retryMs: [1000],
      ...extra,
    },
    revision,
  );
  return { autosave, calls, states, abandoned };
}

const tick = () => vi.advanceTimersByTimeAsync(0);

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("Autosave", () => {
  it("сохраняет после паузы одним запросом", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    autosave.edit({ body: "ab" });
    await vi.advanceTimersByTimeAsync(599);
    expect(calls).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(calls).toHaveLength(1);
    expect(calls[0]?.draft).toEqual({ body: "ab" });
    expect(calls[0]?.base).toBe(1);
  });

  it("сохранения идут строго по одному, ревизия берётся из ответа", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    await vi.advanceTimersByTimeAsync(600);
    // Правка во время сохранения не теряется и не уходит параллельно.
    autosave.edit({ body: "ab" });
    await vi.advanceTimersByTimeAsync(2000);
    expect(calls).toHaveLength(1);
    calls[0]?.resolve({ kind: "saved", revision: 2 });
    await tick();
    expect(calls).toHaveLength(2);
    expect(calls[1]?.base).toBe(2);
    expect(calls[1]?.draft).toEqual({ body: "ab" });
    calls[1]?.resolve({ kind: "saved", revision: 3 });
    await tick();
    expect(autosave.state).toMatchObject({ status: "saved", revision: 3, pending: null });
  });

  it("поля разных правок накапливаются", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ title: "T" });
    autosave.edit({ body: "B" });
    await vi.advanceTimersByTimeAsync(600);
    expect(calls[0]?.draft).toEqual({ title: "T", body: "B" });
  });

  it("ошибка: правка остаётся, повтор через паузу, новее побеждает", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    await vi.advanceTimersByTimeAsync(600);
    autosave.edit({ body: "ab" });
    calls[0]?.reject(new Error("нет связи"));
    await tick();
    expect(autosave.state.status).toBe("error");
    expect(autosave.state.pending).toEqual({ body: "ab" });
    await vi.advanceTimersByTimeAsync(1000);
    expect(calls).toHaveLength(2);
    expect(calls[1]?.draft).toEqual({ body: "ab" });
    expect(calls[1]?.base).toBe(1);
    calls[1]?.resolve({ kind: "saved", revision: 2 });
    await tick();
    expect(autosave.state.status).toBe("saved");
  });

  it("конфликт останавливает сохранение и хранит правку", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    await vi.advanceTimersByTimeAsync(600);
    calls[0]?.resolve({ kind: "conflict" });
    await tick();
    expect(autosave.state.status).toBe("conflict");
    autosave.edit({ body: "ab" });
    await vi.advanceTimersByTimeAsync(5000);
    expect(calls).toHaveLength(1);
    expect(autosave.state.pending).toEqual({ body: "ab" });
    expect(await autosave.flush()).toBe(false);
  });

  it("«оставить мою» сохраняет поверх новой ревизии", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "mine" });
    await vi.advanceTimersByTimeAsync(600);
    calls[0]?.resolve({ kind: "conflict" });
    await tick();
    autosave.keepMine(7);
    await tick();
    expect(calls).toHaveLength(2);
    expect(calls[1]?.base).toBe(7);
    expect(calls[1]?.draft).toEqual({ body: "mine" });
  });

  it("«загрузить новую» отбрасывает правки", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "mine" });
    await vi.advanceTimersByTimeAsync(600);
    calls[0]?.resolve({ kind: "conflict" });
    await tick();
    autosave.adopt(9);
    expect(autosave.state).toMatchObject({ status: "saved", revision: 9, pending: null });
    await vi.advanceTimersByTimeAsync(5000);
    expect(calls).toHaveLength(1);
  });

  it("flush сохраняет сразу, без паузы", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    const done = autosave.flush();
    await tick();
    expect(calls).toHaveLength(1);
    calls[0]?.resolve({ kind: "saved", revision: 2 });
    expect(await done).toBe(true);
  });

  it("flush во время сохранения дожидается и дописывает то, что набрали позже", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    await vi.advanceTimersByTimeAsync(600);
    autosave.edit({ body: "ab" });
    const done = autosave.flush();
    calls[0]?.resolve({ kind: "saved", revision: 2 });
    await tick();
    expect(calls).toHaveLength(2);
    calls[1]?.resolve({ kind: "saved", revision: 3 });
    expect(await done).toBe(true);
    expect(autosave.state.revision).toBe(3);
  });

  it("flush при ошибке возвращает false и ничего не теряет", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    const done = autosave.flush();
    await tick();
    calls[0]?.reject(new Error("сбой"));
    await tick();
    // flush пробует ещё раз сразу.
    calls[1]?.reject(new Error("сбой"));
    expect(await done).toBe(false);
    expect(autosave.state.pending).toEqual({ body: "a" });
  });

  it("уход во время сохранения: дописывает в фоне", async () => {
    const { autosave, calls, abandoned } = setup();
    autosave.edit({ body: "a" });
    await vi.advanceTimersByTimeAsync(600);
    autosave.edit({ body: "ab" });
    autosave.release();
    calls[0]?.resolve({ kind: "saved", revision: 2 });
    await tick();
    expect(calls).toHaveLength(2);
    calls[1]?.resolve({ kind: "saved", revision: 3 });
    await tick();
    expect(abandoned).toHaveLength(0);
    expect(autosave.state.status).toBe("saved");
  });

  it("уход и постоянная ошибка: правка отдаётся наружу, а не пропадает", async () => {
    const { autosave, calls, abandoned } = setup(1, { releasedAttempts: 2 });
    autosave.edit({ body: "a" });
    autosave.release();
    await tick();
    calls[0]?.reject(new Error("нет связи"));
    await vi.advanceTimersByTimeAsync(1000);
    calls[1]?.reject(new Error("нет связи"));
    await tick();
    expect(abandoned).toEqual([{ body: "a" }]);
  });

  it("повторный монтаж отменяет уход", async () => {
    const { autosave, calls, abandoned } = setup(1, { releasedAttempts: 1 });
    autosave.edit({ body: "a" });
    autosave.release();
    autosave.attach();
    await tick();
    calls[0]?.reject(new Error("сбой"));
    await tick();
    expect(abandoned).toHaveLength(0);
  });

  it("задача удалена: сохранение останавливается", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    await vi.advanceTimersByTimeAsync(600);
    calls[0]?.resolve({ kind: "gone" });
    await tick();
    expect(autosave.state.status).toBe("gone");
    autosave.edit({ body: "b" });
    await vi.advanceTimersByTimeAsync(5000);
    expect(calls).toHaveLength(1);
  });

  it("discard забывает правки и не сообщает об отказе", async () => {
    const { autosave, calls, abandoned } = setup(1, { releasedAttempts: 1 });
    autosave.edit({ body: "a" });
    autosave.discard();
    autosave.release();
    await vi.advanceTimersByTimeAsync(5000);
    expect(calls).toHaveLength(0);
    expect(abandoned).toHaveLength(0);
    expect(autosave.state).toMatchObject({ status: "saved", pending: null });
  });

  it("clear убирает поле: набранное и стёртое название не уходит", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ title: "Z" });
    autosave.clear("title");
    expect(autosave.state.status).toBe("saved");
    await vi.advanceTimersByTimeAsync(5000);
    expect(calls).toHaveLength(0);
    autosave.edit({ title: "Z", body: "b" });
    autosave.clear("title");
    await vi.advanceTimersByTimeAsync(600);
    expect(calls[0]?.draft).toEqual({ body: "b" });
  });

  it("dispose после удаления не считает правки потерянными", async () => {
    const { autosave, calls, abandoned } = setup(1, { releasedAttempts: 1 });
    autosave.edit({ body: "a" });
    autosave.dispose();
    autosave.release();
    await vi.advanceTimersByTimeAsync(5000);
    expect(calls).toHaveLength(0);
    expect(abandoned).toHaveLength(0);
  });

  it("отказ отдаёт ревизию, на которой делались правки", async () => {
    const seen: number[] = [];
    const { autosave, calls } = setup(4, { releasedAttempts: 1 });
    void seen;
    autosave.edit({ body: "a" });
    autosave.release();
    await tick();
    calls[0]?.reject(new Error("сбой"));
    await tick();
    expect(autosave.state.revision).toBe(4);
  });

  it("markConflict: правки сохраняются только после решения", async () => {
    const { autosave, calls } = setup();
    autosave.edit({ body: "a" });
    autosave.markConflict();
    await vi.advanceTimersByTimeAsync(5000);
    expect(calls).toHaveLength(0);
    autosave.keepMine(5);
    await tick();
    expect(calls[0]?.base).toBe(5);
  });
});
