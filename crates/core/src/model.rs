//! Типы домена. Повторяются в `ui/src/api/types.ts` — меняйте вместе.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::Due;

macro_rules! id_type {
    ($($(#[$meta:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub i64);

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }

        impl std::str::FromStr for $name {
            type Err = std::num::ParseIntError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                s.parse().map(Self)
            }
        }
    )+};
}

id_type! {
    /// Идентификатор доски.
    BoardId,
    /// Идентификатор колонки.
    ColumnId,
    /// Идентификатор задачи.
    TaskId,
    /// Идентификатор чекбокса.
    ItemId,
    /// Идентификатор шаблона.
    TemplateId,
}

/// Доска.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    /// Идентификатор.
    pub id: BoardId,
    /// Название.
    pub name: String,
    /// Число задач не в завершающих колонках.
    pub open_tasks: i64,
}

/// Колонка доски.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    /// Идентификатор.
    pub id: ColumnId,
    /// Доска.
    pub board_id: BoardId,
    /// Название.
    pub name: String,
    /// Завершающая колонка («Готово»): её чекбоксы не попадают в «Сегодня».
    pub is_done: bool,
}

/// Описание колонки при создании доски.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewColumn {
    /// Название.
    pub name: String,
    /// Завершающая ли колонка.
    pub is_done: bool,
}

/// Изменения колонки; `None` — не менять.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnPatch {
    /// Новое название.
    pub name: Option<String>,
    /// Новый признак завершения.
    pub is_done: Option<bool>,
}

/// Задача целиком.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    /// Идентификатор.
    pub id: TaskId,
    /// Доска.
    pub board_id: BoardId,
    /// Колонка.
    pub column_id: ColumnId,
    /// Заголовок.
    pub title: String,
    /// Содержимое в markdown — источник истины для чекбоксов.
    pub body: String,
    /// Растёт при каждом изменении заголовка или тела.
    pub revision: i64,
    /// Ключ встречи, из которой создана задача.
    pub event_key: Option<String>,
    /// Создана (местное время).
    pub created_at: NaiveDateTime,
    /// Изменена (местное время).
    pub updated_at: NaiveDateTime,
}

/// Данные новой задачи.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTask {
    /// Колонка; задача встаёт в её конец.
    pub column_id: ColumnId,
    /// Заголовок.
    pub title: String,
    /// Содержимое в markdown.
    pub body: String,
    /// Ключ встречи.
    pub event_key: Option<String>,
}

/// Изменения задачи; `None` — не менять.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskPatch {
    /// Новый заголовок.
    pub title: Option<String>,
    /// Новое содержимое.
    pub body: Option<String>,
}

/// Карточка задачи на доске.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskCard {
    /// Идентификатор.
    pub id: TaskId,
    /// Колонка.
    pub column_id: ColumnId,
    /// Заголовок.
    pub title: String,
    /// Всего чекбоксов.
    pub items_total: i64,
    /// Выполнено чекбоксов.
    pub items_done: i64,
    /// Ближайший срок среди невыполненных чекбоксов.
    pub next_due: Option<Due>,
    /// Создана ли из встречи.
    pub from_event: bool,
}

/// Колонка вместе с карточками.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnView {
    /// Колонка.
    pub column: Column,
    /// Карточки по порядку.
    pub cards: Vec<TaskCard>,
}

/// Доска вместе с колонками и карточками.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardView {
    /// Доска.
    pub board: Board,
    /// Колонки по порядку.
    pub columns: Vec<ColumnView>,
}

/// Чекбокс задачи (производный индекс от markdown).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChecklistItem {
    /// Идентификатор, стабильный при правке текста.
    pub id: ItemId,
    /// Задача.
    pub task_id: TaskId,
    /// Номер строки в `body`, с нуля.
    pub line: usize,
    /// Текст без срока, с разметкой.
    pub text: String,
    /// Выполнен ли.
    pub done: bool,
    /// Срок.
    pub due: Option<Due>,
}

/// Строка экрана «Сегодня».
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgendaItem {
    /// Чекбокс.
    pub item_id: ItemId,
    /// Задача.
    pub task_id: TaskId,
    /// Заголовок задачи.
    pub task_title: String,
    /// Доска.
    pub board_id: BoardId,
    /// Название доски.
    pub board_name: String,
    /// Текст чекбокса без разметки.
    pub text: String,
    /// Срок.
    pub due: Due,
}

/// Результат поиска.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    /// Задача.
    pub task_id: TaskId,
    /// Заголовок.
    pub title: String,
    /// Название доски.
    pub board_name: String,
    /// Название колонки.
    pub column_name: String,
}

/// Шаблон задачи, принадлежит доске.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Template {
    /// Идентификатор.
    pub id: TemplateId,
    /// Доска.
    pub board_id: BoardId,
    /// Название шаблона.
    pub name: String,
    /// Содержимое новой задачи с подстановками.
    pub body: String,
    /// Применяется к новым задачам доски сам; не больше одного на доску.
    pub is_default: bool,
}

/// Данные нового шаблона.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewTemplate {
    /// Доска.
    pub board_id: BoardId,
    /// Название шаблона.
    pub name: String,
    /// Содержимое.
    pub body: String,
    /// Шаблон по умолчанию.
    pub is_default: bool,
}

/// Изменения шаблона; `None` — не менять.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TemplatePatch {
    /// Новое название.
    pub name: Option<String>,
    /// Новое содержимое.
    pub body: Option<String>,
    /// Новый признак «по умолчанию».
    pub is_default: Option<bool>,
}

/// Каким шаблоном наполнить новую задачу.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum TemplateChoice {
    /// Шаблон доски по умолчанию, если он есть.
    Default,
    /// Пустая задача.
    Empty,
    /// Конкретный шаблон.
    Template(TemplateId),
}

/// Встреча из «Календаря».
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    /// Уникальный ключ конкретного повторения: идентификатор события и начало.
    pub key: String,
    /// Название.
    pub title: String,
    /// Начало (местное время).
    pub start: NaiveDateTime,
    /// Конец (местное время).
    pub end: NaiveDateTime,
    /// На весь день.
    pub all_day: bool,
    /// Место.
    pub location: Option<String>,
    /// Ссылка.
    pub url: Option<String>,
    /// Описание.
    pub notes: Option<String>,
    /// Участники: имя или адрес.
    pub attendees: Vec<String>,
    /// Название календаря.
    pub calendar: String,
}

/// Состояние доступа к данным Mac.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// Ещё не спрашивали.
    NotDetermined,
    /// Запрещён.
    Denied,
    /// Разрешён.
    Granted,
}

/// Итог синхронизации с «Напоминаниями».
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncReport {
    /// Создано напоминаний.
    pub created: usize,
    /// Отправлено изменений.
    pub pushed: usize,
    /// Получено изменений.
    pub pulled: usize,
    /// Удалено напоминаний.
    pub deleted: usize,
    /// Отвязано: пользователь удалил напоминание.
    pub unlinked: usize,
    /// Не выполнялась: её уже ведёт другой процесс.
    pub skipped: bool,
}
