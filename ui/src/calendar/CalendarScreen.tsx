import { useCallback, useState } from "react";
import { api, type CalendarEvent, type EventEntry, toApiError } from "../api";
import { useApp } from "../shared/AppContext";
import { formatDayHeading, formatEventTime } from "../shared/dates";
import { Icon } from "../shared/icons";
import { Screen } from "../shared/Screen";
import { EmptyState, ErrorState, LoadingState } from "../shared/states";
import { useLive } from "../shared/useLive";
import { useNow } from "../shared/useNow";
import { EventTaskDialog } from "./EventTaskDialog";
import "./calendar.css";

interface Day {
  date: string;
  entries: EventEntry[];
}

/** Группирует встречи по дню начала; порядок — как пришли. */
export function groupByDay(entries: EventEntry[]): Day[] {
  const days: Day[] = [];
  for (const entry of entries) {
    const date = entry.event.start.slice(0, 10);
    const last = days.at(-1);
    if (last?.date === date) last.entries.push(entry);
    else days.push({ date, entries: [entry] });
  }
  return days;
}

export function CalendarScreen() {
  const { navigate } = useApp();
  const now = useNow();
  const load = useCallback(() => api.events(7), []);
  const { data, error, loading, reload } = useLive(load);
  const [creating, setCreating] = useState<CalendarEvent | null>(null);

  return (
    <Screen title="Календарь" subtitle="Встречи на ближайшие 7 дней">
      {loading ? (
        <LoadingState />
      ) : data === null ? (
        toApiError(error).kind === "access" ? (
          <AccessHelp message={toApiError(error).message} onRetry={reload} />
        ) : (
          <ErrorState error={error} onRetry={reload} />
        )
      ) : data.length === 0 ? (
        <EmptyState
          title="Встреч нет"
          hint="На ближайшую неделю в «Календаре» ничего не запланировано."
        />
      ) : (
        <div className="cal">
          {groupByDay(data).map((day) => (
            <section
              key={day.date}
              className="cal-day"
              aria-label={formatDayHeading(day.date, now)}
            >
              <h2 className="cal-heading">{formatDayHeading(day.date, now)}</h2>
              <ul className="cal-list">
                {day.entries.map(({ event, task_id }) => (
                  <li key={event.key} className="cal-row">
                    <span className="cal-time">
                      {formatEventTime(event.start, event.end, event.all_day)}
                    </span>
                    <div className="cal-main">
                      <span className="cal-title">{event.title}</span>
                      <span className="cal-meta">
                        <span>{event.calendar}</span>
                        {event.location && (
                          <span>
                            <Icon name="pin" size={12} /> {event.location}
                          </span>
                        )}
                        {event.attendees.length > 0 && (
                          <span>
                            <Icon name="people" size={12} /> {event.attendees.length}
                          </span>
                        )}
                      </span>
                    </div>
                    {task_id === null ? (
                      <button type="button" className="btn" onClick={() => setCreating(event)}>
                        Сделать задачу
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="btn btn-quiet"
                        onClick={() => navigate({ name: "task", taskId: task_id })}
                      >
                        Открыть задачу
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}
      {creating && (
        <EventTaskDialog
          event={creating}
          onClose={() => setCreating(null)}
          onCreated={() => {
            setCreating(null);
            reload();
          }}
        />
      )}
    </Screen>
  );
}

function AccessHelp({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div className="state" role="alert">
      <Icon name="calendar" size={20} className="state-icon" />
      <p className="state-title">Нет доступа к «Календарю»</p>
      <p className="state-hint">{message}</p>
      <ol className="cal-steps">
        <li>Откройте «Системные настройки» → «Конфиденциальность и безопасность» → «Календари».</li>
        <li>Включите «Верстак» в списке.</li>
        <li>Вернитесь сюда и нажмите «Повторить».</li>
      </ol>
      <button type="button" className="btn" onClick={onRetry}>
        Повторить
      </button>
    </div>
  );
}
