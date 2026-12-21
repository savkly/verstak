import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api";

interface LiveState<T> {
  data: T | null;
  error: unknown;
  /** Идёт первая загрузка (данных ещё нет). */
  loading: boolean;
}

export interface Live<T> extends LiveState<T> {
  /** Перечитать без мигания: старые данные остаются на экране. */
  reload: () => void;
  /**
   * Меняет данные сразу (оптимистично). Ответы, отправленные раньше, больше не применятся,
   * поэтому они не затрут правку.
   */
  mutate: (update: (current: T) => T) => void;
}

interface Options {
  /** Пока `true` (идёт перетаскивание), свежие данные не применяются, а откладываются. */
  paused?: boolean;
  /** Перечитывать ещё и по таймеру, мс. */
  pollMs?: number;
}

/**
 * Загружает данные экрана и держит их свежими: по `api.onStoreChanged`, по `reload()` и по
 * таймеру. Ответы нумеруются, и устаревший ответ никогда не заменяет более новый.
 * При смене `load` данные сбрасываются и показывается загрузка.
 */
export function useLive<T>(load: () => Promise<T>, options: Options = {}): Live<T> {
  const { paused = false, pollMs } = options;
  const [state, setState] = useState<LiveState<T>>({ data: null, error: null, loading: true });
  const sequence = useRef(0);
  const pausedRef = useRef(paused);
  const deferred = useRef(false);
  const generation = useRef(load);

  const fetchData = useCallback(() => {
    sequence.current += 1;
    const mine = sequence.current;
    load().then(
      (data) => {
        if (mine !== sequence.current) return;
        if (pausedRef.current) {
          deferred.current = true;
          return;
        }
        setState({ data, error: null, loading: false });
      },
      (error: unknown) => {
        if (mine !== sequence.current) return;
        // Ошибка фонового обновления не стирает то, что уже на экране.
        setState((current) => ({ data: current.data, error, loading: false }));
      },
    );
  }, [load]);

  if (generation.current !== load) {
    generation.current = load;
    setState({ data: null, error: null, loading: true });
  }

  useEffect(() => {
    pausedRef.current = paused;
    if (!paused && deferred.current) {
      deferred.current = false;
      fetchData();
    }
  }, [paused, fetchData]);

  useEffect(() => {
    fetchData();
    const off = api.onStoreChanged(fetchData);
    const timer = pollMs ? window.setInterval(fetchData, pollMs) : undefined;
    return () => {
      off();
      if (timer !== undefined) window.clearInterval(timer);
      sequence.current += 1;
    };
  }, [fetchData, pollMs]);

  const mutate = useCallback((update: (current: T) => T) => {
    sequence.current += 1;
    setState((current) =>
      current.data === null ? current : { ...current, data: update(current.data) },
    );
  }, []);

  return { ...state, reload: fetchData, mutate };
}
