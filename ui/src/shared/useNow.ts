import { useEffect, useState } from "react";

/** Текущее время, обновляется раз в `ms`: подписи вроде «5 мин назад» не застывают. */
export function useNow(ms = 30_000): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), ms);
    return () => window.clearInterval(timer);
  }, [ms]);
  return now;
}
