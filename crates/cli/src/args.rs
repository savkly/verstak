//! Описание командной строки: команды, параметры, русские синонимы.

use std::str::FromStr;

use clap::{ArgGroup, Args, Parser, Subcommand};
use verstak_core::{ItemId, TaskId};

/// Верстак — доски, задачи и сроки в терминале
#[derive(Debug, Parser)]
#[command(
    name = "verstak",
    version,
    arg_required_else_help = true,
    after_help = "Примеры:\n  verstak board create Работа --columns \"Идеи,В работе,Готово\"\n  verstak task add \"Позвонить Ане\" --due \"завтра 15:00\"\n  verstak today\n  verstak --json task list\n\nКоды выхода: 0 — успех, 1 — ошибка, 2 — неверные аргументы,\n3 — не найдено, 4 — конфликт сохранения, 5 — нет доступа."
)]
pub struct Cli {
    /// Вывод в формате JSON (для скриптов и ИИ-агентов)
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

/// Верхнеуровневые команды.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Доски: список, показ, создание, переименование, удаление
    #[command(visible_alias = "доска")]
    Board {
        #[command(subcommand)]
        cmd: BoardCmd,
    },
    /// Колонки доски
    #[command(visible_alias = "колонка")]
    Column {
        #[command(subcommand)]
        cmd: ColumnCmd,
    },
    /// Задачи
    #[command(visible_alias = "задача")]
    Task {
        #[command(subcommand)]
        cmd: TaskCmd,
    },
    /// Пункты (чекбоксы) задачи
    #[command(visible_alias = "пункт")]
    Item {
        #[command(subcommand)]
        cmd: ItemCmd,
    },
    /// Шаблоны задач доски
    #[command(visible_alias = "шаблон")]
    Template {
        #[command(subcommand)]
        cmd: TemplateCmd,
    },
    /// Просроченные и ближайшие пункты со всех досок
    #[command(visible_alias = "сегодня")]
    Today {
        /// Сколько дней вперёд показывать (по умолчанию 0 — только сегодня и просрочено)
        #[arg(long, value_name = "N", default_value_t = 0, hide_default_value = true,
            value_parser = parse_count)]
        days: u32,
    },
    /// Поиск по заголовкам и тексту задач
    #[command(visible_alias = "поиск")]
    Search {
        /// Что искать
        #[arg(value_name = "ЗАПРОС", required = true)]
        query: Vec<String>,
    },
    /// Встречи из «Календаря»
    #[command(visible_alias = "календарь")]
    Calendar {
        #[command(subcommand)]
        cmd: CalendarCmd,
    },
    /// Синхронизация с «Напоминаниями»: now (по умолчанию), on, off
    #[command(visible_alias = "синхронизация")]
    Sync {
        #[command(subcommand)]
        cmd: Option<SyncCmd>,
    },
    /// Путь к базе и состояние доступов
    #[command(visible_alias = "инфо")]
    Info,
}

/// Выбор доски: общий параметр.
#[derive(Debug, Args)]
pub struct BoardOpt {
    /// Доска: номер или название (по умолчанию — единственная или VERSTAK_BOARD)
    #[arg(long, value_name = "ДОСКА")]
    pub board: Option<String>,
}

/// Доски.
#[derive(Debug, Subcommand)]
pub enum BoardCmd {
    /// Список досок
    #[command(visible_alias = "список")]
    List,
    /// Доска с колонками и карточками
    #[command(visible_alias = "показать")]
    Show {
        /// Доска: номер или название
        #[arg(value_name = "ДОСКА")]
        board: Option<String>,
    },
    /// Создать доску
    #[command(visible_alias = "создать")]
    Create {
        /// Название доски
        #[arg(value_name = "ИМЯ")]
        name: String,
        /// Колонки через запятую; последняя — завершающая (по умолчанию: Входящие,В работе,Готово)
        #[arg(long, value_name = "СПИСОК")]
        columns: Option<String>,
    },
    /// Переименовать доску
    #[command(visible_alias = "переименовать")]
    Rename {
        /// Доска: номер или название
        #[arg(value_name = "ДОСКА")]
        board: String,
        /// Новое название
        #[arg(value_name = "ИМЯ")]
        name: String,
    },
    /// Удалить доску со всеми задачами
    #[command(visible_alias = "удалить")]
    Delete {
        /// Доска: номер или название
        #[arg(value_name = "ДОСКА")]
        board: String,
        /// Не спрашивать подтверждение
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

/// Колонки.
#[derive(Debug, Subcommand)]
pub enum ColumnCmd {
    /// Добавить колонку в конец доски
    #[command(visible_alias = "добавить")]
    Add {
        /// Название колонки
        #[arg(value_name = "ИМЯ")]
        name: String,
        /// Сделать колонку завершающей
        #[arg(long)]
        done: bool,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Переименовать колонку
    #[command(visible_alias = "переименовать")]
    Rename {
        /// Колонка: номер (позиция) или название
        #[arg(value_name = "КОЛОНКА")]
        column: String,
        /// Новое название
        #[arg(value_name = "ИМЯ")]
        name: String,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Переставить колонку на другую позицию
    #[command(visible_alias = "переместить")]
    Move {
        /// Колонка: номер (позиция) или название
        #[arg(value_name = "КОЛОНКА")]
        column: String,
        /// Новая позиция, с единицы
        #[arg(value_name = "ПОЗИЦИЯ", value_parser = parse_position)]
        position: usize,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Сделать колонку завершающей (--on) или обычной (--off)
    #[command(visible_alias = "готова", group(ArgGroup::new("режим").required(true).args(["on", "off"])))]
    Done {
        /// Колонка: номер (позиция) или название
        #[arg(value_name = "КОЛОНКА")]
        column: String,
        /// Колонка завершающая: её чекбоксы не попадают в «Сегодня»
        #[arg(long)]
        on: bool,
        /// Колонка обычная
        #[arg(long)]
        off: bool,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Удалить колонку
    #[command(visible_alias = "удалить")]
    Delete {
        /// Колонка: номер (позиция) или название
        #[arg(value_name = "КОЛОНКА")]
        column: String,
        /// Не спрашивать подтверждение
        #[arg(short = 'y', long)]
        yes: bool,
        #[command(flatten)]
        target: BoardOpt,
    },
}

/// Задачи.
#[derive(Debug, Subcommand)]
pub enum TaskCmd {
    /// Список задач доски
    #[command(visible_alias = "список")]
    List {
        /// Показать только эту колонку: номер или название
        #[arg(long, value_name = "КОЛОНКА")]
        column: Option<String>,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Задача целиком: текст и пункты
    #[command(visible_alias = "показать")]
    Show {
        /// Номер задачи
        #[arg(value_name = "НОМЕР", value_parser = parse_id::<TaskId>)]
        id: TaskId,
    },
    /// Создать задачу
    #[command(visible_alias = "добавить")]
    Add {
        /// Заголовок задачи
        #[arg(value_name = "ЗАГОЛОВОК", allow_hyphen_values = true)]
        title: String,
        /// Колонка: номер (позиция) или название (по умолчанию — первая)
        #[arg(long, value_name = "КОЛОНКА")]
        column: Option<String>,
        /// Шаблон: название или номер (по умолчанию — шаблон доски по умолчанию)
        #[arg(long, value_name = "ШАБЛОН", conflicts_with_all = ["no_template", "body", "body_file"])]
        template: Option<String>,
        /// Не применять шаблон
        #[arg(long)]
        no_template: bool,
        /// Текст задачи в markdown
        #[arg(
            long,
            value_name = "ТЕКСТ",
            conflicts_with = "body_file",
            allow_hyphen_values = true
        )]
        body: Option<String>,
        /// Взять текст из файла (`-` — со стандартного ввода)
        #[arg(long, value_name = "ПУТЬ")]
        body_file: Option<String>,
        /// Срок: добавит в конец чекбокс «- [ ] заголовок @срок» («завтра 15:00», «25.12», «пт»)
        #[arg(long, value_name = "СРОК")]
        due: Option<String>,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Изменить заголовок или текст (без параметров — в $EDITOR)
    #[command(visible_alias = "изменить")]
    Edit {
        /// Номер задачи
        #[arg(value_name = "НОМЕР", value_parser = parse_id::<TaskId>)]
        id: TaskId,
        /// Новый заголовок
        #[arg(long, value_name = "ЗАГОЛОВОК")]
        title: Option<String>,
        /// Новый текст в markdown
        #[arg(
            long,
            value_name = "ТЕКСТ",
            conflicts_with = "body_file",
            allow_hyphen_values = true
        )]
        body: Option<String>,
        /// Взять новый текст из файла (`-` — со стандартного ввода)
        #[arg(long, value_name = "ПУТЬ")]
        body_file: Option<String>,
        /// Сохранить, только если ревизия задачи не изменилась (см. `task show --json`)
        #[arg(long, value_name = "РЕВИЗИЯ")]
        revision: Option<i64>,
    },
    /// Дописать markdown в конец задачи
    #[command(visible_alias = "дописать")]
    Append {
        /// Номер задачи
        #[arg(value_name = "НОМЕР", value_parser = parse_id::<TaskId>)]
        id: TaskId,
        /// Что дописать (`-` — со стандартного ввода)
        #[arg(value_name = "MARKDOWN", allow_hyphen_values = true)]
        text: String,
        /// Сохранить, только если ревизия задачи не изменилась (см. `task show --json`)
        #[arg(long, value_name = "РЕВИЗИЯ")]
        revision: Option<i64>,
    },
    /// Перенести задачу в колонку
    #[command(visible_alias = "переместить")]
    Move {
        /// Номер задачи
        #[arg(value_name = "НОМЕР", value_parser = parse_id::<TaskId>)]
        id: TaskId,
        /// Колонка: номер (позиция) или название
        #[arg(value_name = "КОЛОНКА")]
        column: String,
        /// Место в колонке, с единицы (по умолчанию — в конец)
        #[arg(long, value_name = "ПОЗИЦИЯ", value_parser = parse_position)]
        position: Option<usize>,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Удалить задачу
    #[command(visible_alias = "удалить")]
    Delete {
        /// Номер задачи
        #[arg(value_name = "НОМЕР", value_parser = parse_id::<TaskId>)]
        id: TaskId,
        /// Не спрашивать подтверждение
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

/// Пункты (чекбоксы).
#[derive(Debug, Subcommand)]
pub enum ItemCmd {
    /// Пункты задачи
    #[command(visible_alias = "список")]
    List {
        /// Номер задачи
        #[arg(value_name = "ЗАДАЧА", value_parser = parse_id::<TaskId>)]
        task: TaskId,
    },
    /// Добавить пункт в конец задачи
    #[command(visible_alias = "добавить")]
    Add {
        /// Номер задачи
        #[arg(value_name = "ЗАДАЧА", value_parser = parse_id::<TaskId>)]
        task: TaskId,
        /// Текст пункта
        #[arg(value_name = "ТЕКСТ", allow_hyphen_values = true)]
        text: String,
        /// Срок: «завтра 15:00», «25.12», «пт»
        #[arg(long, value_name = "СРОК")]
        due: Option<String>,
    },
    /// Отметить пункт выполненным
    #[command(visible_alias = "готово")]
    Done {
        /// Номер пункта
        #[arg(value_name = "ПУНКТ", value_parser = parse_id::<ItemId>)]
        id: ItemId,
    },
    /// Снять отметку о выполнении
    #[command(visible_alias = "вернуть")]
    Undone {
        /// Номер пункта
        #[arg(value_name = "ПУНКТ", value_parser = parse_id::<ItemId>)]
        id: ItemId,
    },
    /// Назначить срок пункту или снять его (--clear)
    #[command(visible_alias = "срок", group(ArgGroup::new("срок_или_снять").required(true).args(["due", "clear"])))]
    Due {
        /// Номер пункта
        #[arg(value_name = "ПУНКТ", value_parser = parse_id::<ItemId>)]
        id: ItemId,
        /// Срок: «завтра 15:00», «25.12», «пт»
        #[arg(value_name = "СРОК")]
        due: Option<String>,
        /// Убрать срок
        #[arg(long)]
        clear: bool,
    },
}

/// Шаблоны.
#[derive(Debug, Subcommand)]
pub enum TemplateCmd {
    /// Шаблоны доски
    #[command(visible_alias = "список")]
    List {
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Показать шаблон
    #[command(visible_alias = "показать")]
    Show {
        /// Шаблон: название или номер
        #[arg(value_name = "ШАБЛОН")]
        template: String,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Создать шаблон
    #[command(visible_alias = "создать")]
    Create {
        /// Название шаблона
        #[arg(value_name = "ИМЯ")]
        name: String,
        /// Содержимое в markdown с подстановками {{дата}}, {{доска}}, {{название}}
        #[arg(
            long,
            value_name = "ТЕКСТ",
            conflicts_with = "body_file",
            allow_hyphen_values = true
        )]
        body: Option<String>,
        /// Взять содержимое из файла (`-` — со стандартного ввода)
        #[arg(long, value_name = "ПУТЬ")]
        body_file: Option<String>,
        /// Применять шаблон к новым задачам доски сам
        #[arg(long)]
        default: bool,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Изменить шаблон (без --name и текста — содержимое в $EDITOR)
    #[command(visible_alias = "изменить")]
    Edit {
        /// Шаблон: название или номер
        #[arg(value_name = "ШАБЛОН")]
        template: String,
        /// Новое название
        #[arg(long, value_name = "ИМЯ")]
        name: Option<String>,
        /// Новое содержимое
        #[arg(
            long,
            value_name = "ТЕКСТ",
            conflicts_with = "body_file",
            allow_hyphen_values = true
        )]
        body: Option<String>,
        /// Взять новое содержимое из файла (`-` — со стандартного ввода)
        #[arg(long, value_name = "ПУТЬ")]
        body_file: Option<String>,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Сделать шаблон шаблоном по умолчанию (--off — снять)
    #[command(visible_alias = "по-умолчанию")]
    Default {
        /// Шаблон: название или номер
        #[arg(value_name = "ШАБЛОН")]
        template: String,
        /// Снять признак «по умолчанию»
        #[arg(long)]
        off: bool,
        #[command(flatten)]
        target: BoardOpt,
    },
    /// Удалить шаблон
    #[command(visible_alias = "удалить")]
    Delete {
        /// Шаблон: название или номер
        #[arg(value_name = "ШАБЛОН")]
        template: String,
        #[command(flatten)]
        target: BoardOpt,
    },
}

/// Синхронизация с «Напоминаниями».
#[derive(Debug, Subcommand)]
pub enum SyncCmd {
    /// Синхронизировать сейчас (то же, что `verstak sync`)
    #[command(visible_alias = "сейчас")]
    Now,
    /// Включить фоновую синхронизацию в окне (запросит доступ)
    #[command(visible_alias = "вкл")]
    On,
    /// Выключить фоновую синхронизацию
    #[command(visible_alias = "выкл")]
    Off,
}

/// Календарь.
#[derive(Debug, Subcommand)]
pub enum CalendarCmd {
    /// Ближайшие встречи с номерами
    #[command(visible_alias = "список")]
    List {
        /// Сколько дней вперёд (по умолчанию 7)
        #[arg(long, value_name = "N", default_value_t = DEFAULT_CALENDAR_DAYS,
            hide_default_value = true, value_parser = parse_count)]
        days: u32,
    },
    /// Сделать задачу из встречи
    #[command(visible_alias = "импорт")]
    Import {
        /// Номер встречи из `calendar list` или её ключ
        #[arg(value_name = "ВСТРЕЧА")]
        event: String,
        /// Колонка: номер (позиция) или название (по умолчанию — первая)
        #[arg(long, value_name = "КОЛОНКА")]
        column: Option<String>,
        /// Шаблон: название или номер (по умолчанию — шаблон доски по умолчанию)
        #[arg(long, value_name = "ШАБЛОН", conflicts_with = "no_template")]
        template: Option<String>,
        /// Не применять шаблон
        #[arg(long)]
        no_template: bool,
        /// Тот же диапазон, что в `calendar list` (по умолчанию 7)
        #[arg(long, value_name = "N", default_value_t = DEFAULT_CALENDAR_DAYS,
            hide_default_value = true, value_parser = parse_count)]
        days: u32,
        #[command(flatten)]
        target: BoardOpt,
    },
}

/// Сколько дней показывает `calendar list`, если не сказано иное.
pub const DEFAULT_CALENDAR_DAYS: u32 = 7;

/// Разбирает номер: `12` или `#12`; нуль и отрицательные не годятся.
pub fn parse_id<T: FromStr>(text: &str) -> Result<T, String> {
    let bad = || format!("«{text}» — не номер, нужно целое число больше нуля");
    match text.trim().trim_start_matches('#').parse::<i64>() {
        Ok(n) if n > 0 => T::from_str(&n.to_string()).map_err(|_| bad()),
        _ => Err(bad()),
    }
}

/// Разбирает позицию с единицы.
fn parse_position(text: &str) -> Result<usize, String> {
    match usize::from_str(text.trim()) {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(format!("«{text}» — не позиция, нужно целое число от 1")),
    }
}

/// Разбирает число дней.
fn parse_count(text: &str) -> Result<u32, String> {
    match u32::from_str(text.trim()) {
        Ok(n) if n <= 3650 => Ok(n),
        _ => Err(format!(
            "«{text}» — не число дней, нужно целое от 0 до 3650"
        )),
    }
}

#[cfg(test)]
mod tests {
    use verstak_core::BoardId;

    use super::*;

    #[test]
    fn ids_accept_hash_and_reject_junk() {
        assert_eq!(parse_id::<TaskId>("12"), Ok(TaskId(12)));
        assert_eq!(parse_id::<TaskId>("#7"), Ok(TaskId(7)));
        assert!(parse_id::<TaskId>("0").is_err());
        assert!(parse_id::<TaskId>("-3").is_err());
        assert!(parse_id::<BoardId>("abc").is_err());
    }

    #[test]
    fn positions_start_at_one() {
        assert_eq!(parse_position("1"), Ok(1));
        assert!(parse_position("0").is_err());
        assert!(parse_position("x").is_err());
    }
}
