/** Начальные данные для браузера и тестов. Сроки считаются от `now`, поэтому всегда «живые». */
import { addDays, isoDate, localDateTime } from "./mockText";
import type { CalendarEvent, Column, Task, Template } from "./types";

export interface Seed {
  boards: { id: number; name: string }[];
  columns: Column[];
  tasks: Task[];
  templates: Template[];
  events: CalendarEvent[];
}

export function seed(now: Date): Seed {
  const day = (offset: number, time?: string) =>
    `${isoDate(addDays(now, offset))}${time ? ` ${time}` : ""}`;
  const stamp = localDateTime(now);
  let taskId = 0;
  const task = (
    boardId: number,
    columnId: number,
    title: string,
    body: string,
    eventKey: string | null = null,
  ): Task => ({
    id: ++taskId,
    board_id: boardId,
    column_id: columnId,
    title,
    body,
    revision: 1,
    event_key: eventKey,
    created_at: stamp,
    updated_at: stamp,
  });

  const columns: Column[] = [
    { id: 1, board_id: 1, name: "Входящие", is_done: false },
    { id: 2, board_id: 1, name: "В работе", is_done: false },
    { id: 3, board_id: 1, name: "Готово", is_done: true },
    { id: 4, board_id: 2, name: "Сделать", is_done: false },
    { id: 5, board_id: 2, name: "Готово", is_done: true },
  ];

  const meetingStart = `${isoDate(addDays(now, 1))}T11:00:00`;
  const meetingEnd = `${isoDate(addDays(now, 1))}T12:00:00`;
  const supplierKey = `supplier-${isoDate(addDays(now, 1))}`;

  const tasks: Task[] = [
    task(
      1,
      1,
      "Подготовить квартальный отчёт",
      `Собрать цифры по продажам и расходам, согласовать с Ольгой.

- [x] Выгрузить продажи из CRM
- [x] Свести расходы по проектам
- [ ] Написать выводы и риски @${day(-2)}
- [ ] Показать черновик Ольге @${day(0, "15:00")}
- [ ] Отправить финальную версию @${day(5)}
`,
    ),
    task(1, 1, "Ответить юристам по договору", "Они ждут ответа по пункту 4.2 про сроки оплаты.\n"),
    task(
      1,
      1,
      "Идеи для презентации",
      "- Начать с одной цифры, а не со слайда про команду\n- Показать до и после на одном экране\n- Не больше семи слайдов\n",
    ),
    task(
      1,
      2,
      "Запуск осенней рассылки",
      `## Что готово

Тексты писем утверждены, осталось собрать список адресов.

- [x] Утвердить тексты
- [ ] Проверить ссылки в письмах @${day(0)}
- [ ] Настроить отправку на вторник @${day(3, "10:00")}
`,
    ),
    task(
      1,
      2,
      "Встреча с подрядчиком",
      `**Когда:** ${day(1, "11:00")}

**Где:** Переговорная «Лофт»

**Участники:** Пётр Иванов, Мария Орлова

- [ ] Взять распечатанную смету @${day(1, "10:30")}
- [ ] Записать договорённости по срокам
`,
      supplierKey,
    ),
    task(
      1,
      2,
      "Обновить договор аренды",
      `- [ ] Запросить у владельца новую редакцию @${day(-5)}
- [ ] Передать юристам на проверку
`,
    ),
    task(
      1,
      3,
      "Настроить доступы новой коллеге",
      "- [x] Почта\n- [x] Таск-трекер\n- [x] Общая папка\n",
    ),
    task(
      2,
      4,
      "Купить подарок маме",
      `День рождения в субботу.

- [ ] Выбрать цветы и открытку
- [ ] Заказать доставку @${day(4)}
`,
    ),
    task(
      2,
      4,
      "Ремонт: выбрать плитку",
      "- [ ] Сравнить три магазина\n- [ ] Посчитать площадь ванной\n- [ ] Заказать образцы\n",
    ),
    task(2, 4, "Записаться к стоматологу", `- [ ] Позвонить в клинику @${day(-1, "09:30")}\n`),
    task(2, 5, "Оплатить интернет", "- [x] Оплатить за декабрь\n"),
  ];

  const templates: Template[] = [
    {
      id: 1,
      board_id: 1,
      name: "Задача",
      is_default: true,
      body: "## Цель\n\n\n## Что сделать\n\n- [ ] \n\nСоздано {{дата}} на доске «{{доска}}».\n",
    },
    {
      id: 2,
      board_id: 1,
      name: "Встреча",
      is_default: false,
      body: "**Когда:** {{дата}} {{время}}\n\n**Где:** {{место}}\n\n**Участники:** {{участники}}\n\n{{описание}}\n\n## Повестка\n\n- \n\n## Итоги\n\n- [ ] Написать итоги @{{дата+1}}\n",
    },
    {
      id: 3,
      board_id: 2,
      name: "Покупка",
      is_default: false,
      body: "Что: {{название}}\n\n- [ ] Сравнить цены\n- [ ] Купить @{{дата+3}}\n",
    },
  ];

  const at = (offset: number, from: string, to: string) => ({
    start: `${isoDate(addDays(now, offset))}T${from}:00`,
    end: `${isoDate(addDays(now, offset))}T${to}:00`,
  });
  const base = {
    all_day: false,
    location: null,
    url: null,
    notes: null,
    attendees: [] as string[],
    calendar: "Работа",
  };
  const events: CalendarEvent[] = [
    {
      ...base,
      key: `standup-${isoDate(now)}`,
      title: "Планёрка команды",
      ...at(0, "10:00", "10:30"),
      url: "https://meet.example.org/team",
      attendees: ["Ольга Смирнова", "Пётр Иванов", "Анна Кузнецова"],
    },
    {
      ...base,
      key: `lunch-${isoDate(now)}`,
      title: "Обед с Анной",
      ...at(0, "13:30", "14:30"),
      calendar: "Личное",
      location: "Кафе «Зерно», Тверская, 7",
    },
    {
      ...base,
      key: supplierKey,
      title: "Встреча с подрядчиком",
      start: meetingStart,
      end: meetingEnd,
      location: "Переговорная «Лофт»",
      attendees: ["Пётр Иванов", "Мария Орлова"],
      notes: "Обсудить смету и сроки второго этапа.",
    },
    {
      ...base,
      key: `review-${isoDate(addDays(now, 2))}`,
      title: "Ревью квартального плана",
      ...at(2, "15:00", "16:00"),
      url: "https://meet.example.org/plan",
      attendees: ["Ольга Смирнова", "Алексей Фролов"],
      notes: "Принести черновик отчёта.",
    },
    {
      ...base,
      key: `trip-${isoDate(addDays(now, 3))}`,
      title: "Поездка в Тулу",
      start: `${isoDate(addDays(now, 3))}T00:00:00`,
      end: `${isoDate(addDays(now, 4))}T00:00:00`,
      all_day: true,
      calendar: "Личное",
    },
    {
      ...base,
      key: `dentist-${isoDate(addDays(now, 5))}`,
      title: "Стоматолог",
      ...at(5, "18:00", "19:00"),
      calendar: "Личное",
      location: "Клиника на Арбате",
    },
  ];

  return {
    boards: [
      { id: 1, name: "Работа" },
      { id: 2, name: "Дом" },
    ],
    columns,
    tasks,
    templates,
    events,
  };
}
