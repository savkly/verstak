/**
 * Автосохранение без React: очередь «одно сохранение за раз», ревизия берётся из ответа
 * предыдущего, правка во время сохранения не теряется.
 */

export type AutosaveStatus =
  /** Всё записано. */
  | "saved"
  /** Есть правки, ждём паузы. */
  | "dirty"
  | "saving"
  /** Последняя попытка не удалась; повторим сами. */
  | "error"
  /** Задачу изменили в другом месте: без решения человека не сохраняем. */
  | "conflict"
  /** Задачи больше нет. */
  | "gone";

export interface AutosaveState {
  status: AutosaveStatus;
  revision: number;
  error: unknown;
  /** Не записанные правки (не пусто в `dirty`, `saving`, `error`, `conflict`). */
  pending: object | null;
}

export type SaveOutcome =
  { kind: "saved"; revision: number } | { kind: "conflict" } | { kind: "gone" };

export interface AutosaveOptions<D extends object> {
  /** Пауза после последней правки, мс. */
  delayMs?: number;
  /** Паузы между повторами после ошибки, мс; последняя повторяется. */
  retryMs?: readonly number[];
  /** Сколько повторов подряд делаем после ухода со страницы, прежде чем сдаться. */
  releasedAttempts?: number;
  /** Записывает правки. Ошибку конфликта и «нет задачи» превращает в `SaveOutcome`; прочее — throw. */
  save: (draft: D, baseRevision: number) => Promise<SaveOutcome>;
  onChange: (state: AutosaveState) => void;
  /** Страница закрыта, а записать так и не удалось. Правки нужно показать человеку. */
  onAbandoned?: (draft: D, error: unknown, baseRevision: number) => void;
  /** Правки записаны; `revision` — новая ревизия. */
  onSaved?: (draft: D, revision: number) => void;
}

function merge<D extends object>(older: D | null, newer: D | null): D | null {
  if (older === null) return newer;
  if (newer === null) return older;
  return Object.assign({}, older, newer);
}

export class Autosave<D extends object> {
  private readonly delayMs: number;
  private readonly retryMs: readonly number[];
  private readonly releasedAttempts: number;
  private pending: D | null = null;
  private revision: number;
  private status: AutosaveStatus = "saved";
  private error: unknown = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private running: Promise<void> | null = null;
  private failures = 0;
  private released = false;
  private disposed = false;

  constructor(
    private readonly options: AutosaveOptions<D>,
    revision: number,
  ) {
    this.delayMs = options.delayMs ?? 600;
    this.retryMs = options.retryMs ?? [1500, 4000, 10_000];
    this.releasedAttempts = options.releasedAttempts ?? 3;
    this.revision = revision;
  }

  get state(): AutosaveState {
    return {
      status: this.status,
      revision: this.revision,
      error: this.error,
      pending: this.pending,
    };
  }

  /** Идёт сохранение или оно вот-вот начнётся: чужие события о базе пока не разбираем. */
  get busy(): boolean {
    return this.status === "saving";
  }

  /** Есть то, чего нет в базе. */
  get hasLocalEdits(): boolean {
    return this.pending !== null || this.status === "saving";
  }

  /** Правка пользователя. Поля накапливаются, пока не уйдут в сохранение. */
  edit(patch: D): void {
    if (this.disposed || this.status === "gone") return;
    this.pending = merge(this.pending, patch);
    this.released = false;
    if (this.status === "conflict") {
      this.emit();
      return;
    }
    if (this.status === "saving") {
      this.emit();
      return;
    }
    this.status = "dirty";
    this.failures = 0;
    this.error = null;
    this.emit();
    this.schedule(this.delayMs);
  }

  /** Записать сейчас и дождаться. `true` — на сервере всё, что набрано. */
  async flush(): Promise<boolean> {
    this.clearTimer();
    if (this.stopped) return false;
    for (let attempt = 0; attempt < 2; attempt++) {
      await this.run();
      if (this.pending === null && !this.running) break;
      if (this.stopped) return false;
    }
    return this.pending === null && this.status === "saved";
  }

  /** Принять чужую версию целиком; наши правки отбрасываются. */
  adopt(revision: number): void {
    this.clearTimer();
    this.pending = null;
    this.revision = revision;
    this.status = "saved";
    this.error = null;
    this.failures = 0;
    this.emit();
  }

  /** Оставить наши правки поверх новой ревизии и сохранить их. */
  keepMine(revision: number): void {
    this.revision = revision;
    this.error = null;
    this.failures = 0;
    if (this.pending === null) {
      this.status = "saved";
      this.emit();
      return;
    }
    this.status = "dirty";
    this.emit();
    this.schedule(0);
  }

  /** Страница закрывается: дописываем в фоне, а если не выходит — сообщаем. */
  release(): void {
    this.released = true;
    if (this.pending === null && !this.running) return;
    void this.backgroundFlush();
  }

  /** Человек отказался от несохранённого: правки забываем, `onAbandoned` не зовём. */
  discard(): void {
    this.clearTimer();
    this.pending = null;
    this.error = null;
    this.failures = 0;
    if (this.status !== "saving" && this.status !== "gone") this.status = "saved";
    this.emit();
  }

  /** Убирает одно поле из ещё не отправленных правок (например, название, которое стёрли обратно). */
  clear(key: keyof D): void {
    if (this.pending === null) return;
    const rest: Partial<D> = { ...this.pending };
    delete rest[key];
    this.pending = Object.keys(rest).length > 0 ? (rest as D) : null;
    if (this.pending === null && this.status === "dirty") {
      this.clearTimer();
      this.status = "saved";
      this.emit();
    }
  }

  /** Это сохранение заведомо конфликтует (правки сделаны на устаревшей ревизии). */
  markConflict(): void {
    this.clearTimer();
    this.status = "conflict";
    this.emit();
  }

  /** Страница снова открыта (повторный монтаж). */
  attach(): void {
    this.released = false;
  }

  /** Конец жизни (задача удалена): очередь сбрасывается. */
  dispose(): void {
    this.disposed = true;
    this.pending = null;
    this.clearTimer();
  }

  private async backgroundFlush(): Promise<void> {
    let attempts = 0;
    while (this.released && !this.disposed && this.pending !== null) {
      if (this.stopped) break;
      attempts += 1;
      this.clearTimer();
      await this.run();
      if (this.pending === null) return;
      if (this.stopped) break;
      if (attempts >= this.releasedAttempts) break;
      await new Promise((resolve) => setTimeout(resolve, this.retryDelay()));
    }
    if (this.released && !this.disposed && this.pending !== null) {
      this.options.onAbandoned?.(this.pending, this.error, this.revision);
    }
  }

  /** Конфликт или удалённая задача: без решения человека не пишем. */
  private get stopped(): boolean {
    const status: AutosaveStatus = this.status;
    return status === "conflict" || status === "gone";
  }

  private retryDelay(): number {
    const index = Math.min(Math.max(this.failures - 1, 0), this.retryMs.length - 1);
    return this.retryMs[index] ?? 1500;
  }

  private schedule(ms: number): void {
    this.clearTimer();
    this.timer = setTimeout(() => {
      this.timer = null;
      void this.run();
    }, ms);
  }

  private clearTimer(): void {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
  }

  private emit(): void {
    if (!this.disposed) this.options.onChange(this.state);
  }

  /** Сохраняет накопленное по одному запросу; пока он идёт, новые правки копятся. */
  private run(): Promise<void> {
    if (this.running) return this.running;
    const job = this.loop().finally(() => {
      this.running = null;
    });
    this.running = job;
    return job;
  }

  private async loop(): Promise<void> {
    while (this.pending !== null && !this.disposed) {
      if (this.stopped) return;
      const draft = this.pending;
      this.pending = null;
      this.status = "saving";
      this.emit();
      let outcome: SaveOutcome;
      try {
        outcome = await this.options.save(draft, this.revision);
      } catch (error) {
        // Правку возвращаем в очередь; то, что набрано за время запроса, новее.
        this.pending = merge(draft, this.pending);
        this.status = "error";
        this.error = error;
        this.failures += 1;
        this.emit();
        if (!this.released) this.schedule(this.retryDelay());
        return;
      }
      if (outcome.kind === "saved") {
        this.revision = outcome.revision;
        this.options.onSaved?.(draft, outcome.revision);
        this.failures = 0;
        this.error = null;
        this.status = this.pending !== null ? "dirty" : "saved";
        this.emit();
        continue;
      }
      this.pending = merge(draft, this.pending);
      this.status = outcome.kind;
      this.emit();
      return;
    }
  }
}
