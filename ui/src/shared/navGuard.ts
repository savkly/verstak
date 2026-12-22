/** Страж навигации: экран с несохранёнными правками регистрирует функцию, её спрашивает любой переход. */
export type Guard = () => Promise<boolean>;

export interface GuardRegistry {
  /** Ставит стража (один на окно). Возвращает функцию снятия; чужого стража она не трогает. */
  register: (guard: Guard) => () => void;
  /** `true` — можно уходить. Если вопрос уже задан, второй вызов ждёт тот же ответ. */
  allow: () => Promise<boolean>;
}

export function createGuardRegistry(): GuardRegistry {
  let current: Guard | null = null;
  let pending: Promise<boolean> | null = null;
  return {
    register: (guard) => {
      current = guard;
      return () => {
        if (current === guard) current = null;
      };
    },
    allow: () => {
      if (!current) return Promise.resolve(true);
      if (pending) return pending;
      // Ошибка стража не должна запирать пользователя на экране.
      const asked = current()
        .catch(() => true)
        .finally(() => {
          pending = null;
        });
      pending = asked;
      return asked;
    },
  };
}

/** Открытый модальный диалог (включая палитру) — тогда горячие клавиши экрана молчат. */
export function openDialog(): HTMLElement | null {
  return document.querySelector("dialog[open]");
}
