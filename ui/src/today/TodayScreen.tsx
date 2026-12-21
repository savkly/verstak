import { useCallback } from "react";
import { type AgendaItem, api } from "../api";
import { useApp } from "../shared/AppContext";
import { DueTape } from "../shared/DueTape";
import { daysFromToday, formatLongDate } from "../shared/dates";
import { Icon } from "../shared/icons";
import { Screen } from "../shared/Screen";
import { EmptyState, ErrorState, LoadingState } from "../shared/states";
import { useToasts } from "../shared/toasts";
import { useLive } from "../shared/useLive";
import { useNow } from "../shared/useNow";
import "./today.css";

interface Group {
  key: string;
  title: string;
  items: AgendaItem[];
}

/** Делит пункты на «Просрочено», «Сегодня» и «Ближайшие 7 дней». */
export function groupAgenda(items: AgendaItem[], now: Date): Group[] {
  const overdue: AgendaItem[] = [];
  const today: AgendaItem[] = [];
  const soon: AgendaItem[] = [];
  for (const item of items) {
    const delta = daysFromToday(item.due, now);
    (delta < 0 ? overdue : delta === 0 ? today : soon).push(item);
  }
  return [
    { key: "overdue", title: "Просрочено", items: overdue },
    { key: "today", title: "Сегодня", items: today },
    { key: "soon", title: "Ближайшие 7 дней", items: soon },
  ].filter((group) => group.items.length > 0);
}

export function TodayScreen() {
  const { navigate, refresh } = useApp();
  const toasts = useToasts();
  const now = useNow();
  const load = useCallback(() => api.agenda(7), []);
  const { data, error, loading, reload, mutate } = useLive(load);

  const setDone = (item: AgendaItem, done: boolean) => {
    if (done) mutate((current) => current.filter((entry) => entry.item_id !== item.item_id));
    api
      .setItemDone(item.item_id, done)
      .then(() => {
        refresh();
        reload();
        if (done) {
          toasts.show(`Выполнено: ${item.text}`, {
            label: "Отменить",
            onClick: () => setDone(item, false),
          });
        }
      })
      .catch((e: unknown) => {
        toasts.fail(e, "Не удалось изменить пункт.");
        reload();
      });
  };

  const groups = data ? groupAgenda(data, now) : [];

  return (
    <Screen title="Сегодня" subtitle={formatLongDate(now)}>
      {loading ? (
        <LoadingState />
      ) : data === null ? (
        <ErrorState error={error} onRetry={reload} />
      ) : groups.length === 0 ? (
        <EmptyState
          title="На сегодня всё"
          hint="Пункты со сроком появятся здесь. Добавьте срок к чекбоксу в задаче, например «@завтра 15:00»."
        />
      ) : (
        <div className="today">
          {groups.map((group) => (
            <section key={group.key} className="today-group" aria-labelledby={`today-${group.key}`}>
              <h2 id={`today-${group.key}`} className="today-heading">
                {group.title}
                <span className="today-count">{group.items.length}</span>
              </h2>
              <ul className="today-list">
                {group.items.map((item) => (
                  <li key={item.item_id} className="today-row">
                    <button
                      type="button"
                      className="check"
                      aria-label={`Выполнить: ${item.text}`}
                      onClick={() => setDone(item, true)}
                    >
                      <Icon name="check" size={12} />
                    </button>
                    <button
                      type="button"
                      className="today-main"
                      onClick={() => navigate({ name: "task", taskId: item.task_id })}
                    >
                      <span className="today-text">{item.text}</span>
                      <span className="today-meta">
                        {item.task_title} · {item.board_name}
                      </span>
                    </button>
                    <DueTape due={item.due} now={now} variant="inline" />
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}
    </Screen>
  );
}
