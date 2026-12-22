import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createMockApi, type MockApi } from "../api/mock";
import { DialogProvider } from "../shared/dialogs";
import { ToastProvider } from "../shared/toasts";

let mock: MockApi;

vi.mock("../api", async (importOriginal) => {
  const original = await importOriginal<typeof import("../api")>();
  return {
    ...original,
    api: new Proxy({} as MockApi, { get: (_target, key) => Reflect.get(mock, key) }),
  };
});

// Настоящий редактор в jsdom не нужен: проверяем страницу, а не Milkdown.
vi.mock("../editor/MarkdownEditor", () => ({
  MarkdownEditor: (props: { initialValue: string; onChange: (value: string) => void }) => (
    <textarea
      aria-label="тело"
      defaultValue={props.initialValue}
      onChange={(event) => props.onChange(event.target.value)}
    />
  ),
}));

const { TaskPage } = await import("./TaskPage");

function open(taskId: number, onBack = vi.fn()) {
  render(
    <ToastProvider>
      <DialogProvider>
        <TaskPage taskId={taskId} onBack={onBack} />
      </DialogProvider>
    </ToastProvider>,
  );
  return onBack;
}

async function firstTask() {
  const boards = await mock.boards();
  const view = await mock.boardView(boards[0]?.id ?? 0);
  const card = view.columns[0]?.cards[0];
  if (!card) throw new Error("в демо-данных нет карточек");
  return mock.task(card.id);
}

const body = () => screen.getByLabelText("тело") as HTMLTextAreaElement;

beforeEach(() => {
  mock = createMockApi({});
});
afterEach(cleanup);

describe("TaskPage", () => {
  it("автосохранение после паузы", async () => {
    const task = await firstTask();
    open(task.id);
    await screen.findByLabelText("тело");
    fireEvent.change(body(), { target: { value: "новый текст" } });
    await waitFor(async () => expect((await mock.task(task.id)).body).toBe("новый текст"), {
      timeout: 3000,
    });
    await screen.findByText("Сохранено");
  });

  it("чужая правка без своих изменений обновляет текст молча", async () => {
    const task = await firstTask();
    open(task.id);
    await screen.findByLabelText("тело");
    await mock.updateTask(task.id, { body: "из терминала" }, task.revision);
    act(() => mock.emitChange());
    await waitFor(() => expect(body().value).toBe("из терминала"));
    expect(screen.queryByText("Задача изменилась в другом месте.")).toBeNull();
  });

  it("чужая правка при своих изменениях: полоса, «Оставить мою» сохраняет поверх", async () => {
    const task = await firstTask();
    open(task.id);
    await screen.findByLabelText("тело");
    // Своя правка ещё не ушла (пауза не прошла), а в базе уже новая ревизия.
    fireEvent.change(body(), { target: { value: "моё" } });
    await mock.updateTask(task.id, { body: "чужое" }, task.revision);
    act(() => mock.emitChange());
    await screen.findByText("Задача изменилась в другом месте.");
    fireEvent.click(screen.getByText("Оставить мою"));
    await waitFor(async () => expect((await mock.task(task.id)).body).toBe("моё"), {
      timeout: 3000,
    });
  });

  it("«Загрузить новую» берёт чужую версию", async () => {
    const task = await firstTask();
    open(task.id);
    await screen.findByLabelText("тело");
    fireEvent.change(body(), { target: { value: "моё" } });
    await mock.updateTask(task.id, { body: "чужое" }, task.revision);
    act(() => mock.emitChange());
    fireEvent.click(await screen.findByText("Загрузить новую"));
    await waitFor(() => expect(body().value).toBe("чужое"));
    expect((await mock.task(task.id)).body).toBe("чужое");
  });

  it("задача удалена в другом месте", async () => {
    const task = await firstTask();
    open(task.id);
    await screen.findByLabelText("тело");
    await mock.deleteTask(task.id);
    act(() => mock.emitChange());
    await screen.findByText("Задача удалена");
  });

  it("назад сначала сохраняет", async () => {
    const task = await firstTask();
    const onBack = open(task.id);
    await screen.findByLabelText("тело");
    fireEvent.change(body(), { target: { value: "до ухода" } });
    fireEvent.keyDown(window, { key: "[", metaKey: true });
    await waitFor(() => expect(onBack).toHaveBeenCalled());
    expect((await mock.task(task.id)).body).toBe("до ухода");
  });

  it("запоздавший старый ответ не откатывает собственное сохранение", async () => {
    const task = await firstTask();
    open(task.id);
    await screen.findByLabelText("тело");
    // Чтение, начатое до сохранения, придёт уже после него.
    const realTask = mock.task.bind(mock);
    let release: () => void = () => undefined;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    let first = true;
    mock.task = async (id) => {
      const snapshot = await realTask(id);
      if (!first) return snapshot;
      first = false;
      await gate;
      return snapshot;
    };
    act(() => mock.emitChange());
    fireEvent.change(body(), { target: { value: "моё свежее" } });
    await waitFor(async () => expect((await realTask(task.id)).body).toBe("моё свежее"), {
      timeout: 3000,
    });
    await screen.findByText("Сохранено");
    release();
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(body().value).toBe("моё свежее");
    expect(screen.queryByText("Задача изменилась в другом месте")).toBeNull();
  });
});
