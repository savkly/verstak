import { describe, expect, it } from "vitest";
import { createGuardRegistry } from "./navGuard";

describe("страж навигации", () => {
  it("без стража уходить можно", async () => {
    expect(await createGuardRegistry().allow()).toBe(true);
  });

  it("возвращает ответ стража", async () => {
    const registry = createGuardRegistry();
    registry.register(async () => false);
    expect(await registry.allow()).toBe(false);
  });

  it("снятый страж больше не спрашивается, чужой не снимается", async () => {
    const registry = createGuardRegistry();
    const off = registry.register(async () => false);
    registry.register(async () => true);
    off();
    expect(await registry.allow()).toBe(true);
  });

  it("одновременные вопросы получают один ответ и один диалог", async () => {
    const registry = createGuardRegistry();
    let asked = 0;
    registry.register(async () => {
      asked += 1;
      return false;
    });
    const answers = await Promise.all([registry.allow(), registry.allow()]);
    expect(answers).toEqual([false, false]);
    expect(asked).toBe(1);
    await registry.allow();
    expect(asked).toBe(2);
  });

  it("упавший страж не блокирует переход", async () => {
    const registry = createGuardRegistry();
    registry.register(() => Promise.reject(new Error("сбой")));
    expect(await registry.allow()).toBe(true);
  });
});
