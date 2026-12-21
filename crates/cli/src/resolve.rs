//! Разрешение досок, колонок и шаблонов по номеру или имени. Чистые функции без базы.

use verstak_core::{Board, Column, Template};

use crate::error::{CliError, Res};

/// Как называть объект в сообщениях.
#[derive(Debug, Clone, Copy)]
pub struct Noun {
    /// «Доска».
    pub title: &'static str,
    /// «не найдена».
    pub missing: &'static str,
    /// «досок», «колонок» — для перечисления «Есть: …».
    pub what: &'static str,
}

/// Доска.
pub const BOARD: Noun = Noun {
    title: "Доска",
    missing: "не найдена",
    what: "доски",
};
/// Колонка.
pub const COLUMN: Noun = Noun {
    title: "Колонка",
    missing: "не найдена",
    what: "колонки",
};
/// Шаблон.
pub const TEMPLATE: Noun = Noun {
    title: "Шаблон",
    missing: "не найден",
    what: "шаблоны",
};

/// Кандидат: номер, по которому его можно указать, и название.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate<'a> {
    /// Номер (идентификатор доски или позиция колонки).
    pub number: i64,
    /// Название.
    pub name: &'a str,
}

/// «1 «Работа», 2 «Дом»».
pub fn list(items: &[Candidate<'_>]) -> String {
    items
        .iter()
        .map(|c| format!("{} «{}»", c.number, c.name))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Выбирает кандидата: номер → точное имя без учёта регистра → единственное совпадение по началу.
pub fn pick(noun: Noun, key: &str, items: &[Candidate<'_>]) -> Res<usize> {
    let key = key.trim();
    if let Ok(number) = key.trim_start_matches('#').parse::<i64>()
        && let Some(index) = items.iter().position(|c| c.number == number)
    {
        return Ok(index);
    }
    let wanted = key.to_lowercase();
    let exact: Vec<usize> = indexes(items, |name| name == wanted);
    match exact.as_slice() {
        [one] => return Ok(*one),
        [] => {}
        many => return Err(ambiguous(noun, key, items, many)),
    }
    let by_prefix = indexes(items, |name| {
        !wanted.is_empty() && name.starts_with(&wanted)
    });
    match by_prefix.as_slice() {
        [one] => Ok(*one),
        [] => Err(CliError::not_found(format!(
            "{} «{key}» {}. Есть: {}.",
            noun.title,
            noun.missing,
            if items.is_empty() {
                "ничего нет".to_string()
            } else {
                list(items)
            }
        ))),
        many => Err(ambiguous(noun, key, items, many)),
    }
}

fn indexes(items: &[Candidate<'_>], test: impl Fn(&str) -> bool) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, c)| test(&c.name.to_lowercase()))
        .map(|(i, _)| i)
        .collect()
}

fn ambiguous(noun: Noun, key: &str, items: &[Candidate<'_>], found: &[usize]) -> CliError {
    let options: Vec<Candidate<'_>> = found.iter().map(|&i| items[i].clone()).collect();
    CliError::invalid(format!(
        "Название «{key}» подходит к нескольким ({}): {}. Уточните название или укажите номер.",
        noun.what,
        list(&options)
    ))
}

fn board_candidates(boards: &[Board]) -> Vec<Candidate<'_>> {
    boards
        .iter()
        .map(|b| Candidate {
            number: b.id.0,
            name: &b.name,
        })
        .collect()
}

/// Доска по ключу; без ключа — единственная, иначе `VERSTAK_BOARD`, иначе ошибка со списком.
pub fn board<'a>(
    boards: &'a [Board],
    explicit: Option<&str>,
    from_env: Option<&str>,
) -> Res<&'a Board> {
    let items = board_candidates(boards);
    let key = explicit.or(from_env.filter(|value| !value.trim().is_empty()));
    match key {
        Some(key) => pick(BOARD, key, &items).map(|i| &boards[i]),
        None => match boards {
            [] => Err(CliError::not_found(
                "Досок пока нет. Создайте первую: verstak board create \"Работа\"",
            )),
            [only] => Ok(only),
            _ => Err(CliError::invalid(format!(
                "Укажите доску: --board <номер или название> либо переменная VERSTAK_BOARD. Доски: {}.",
                list(&items)
            ))),
        },
    }
}

/// Колонка по ключу (номер — позиция с единицы); без ключа — первая.
pub fn column<'a>(columns: &'a [Column], key: Option<&str>) -> Res<&'a Column> {
    let items: Vec<Candidate<'_>> = columns
        .iter()
        .enumerate()
        .map(|(i, c)| Candidate {
            number: i as i64 + 1,
            name: &c.name,
        })
        .collect();
    match key {
        Some(key) => pick(COLUMN, key, &items).map(|i| &columns[i]),
        None => columns.first().ok_or_else(|| {
            CliError::not_found("В доске нет колонок. Добавьте: verstak column add")
        }),
    }
}

/// Шаблон доски по названию или идентификатору.
pub fn template<'a>(templates: &'a [Template], key: &str) -> Res<&'a Template> {
    let items: Vec<Candidate<'_>> = templates
        .iter()
        .map(|t| Candidate {
            number: t.id.0,
            name: &t.name,
        })
        .collect();
    pick(TEMPLATE, key, &items).map(|i| &templates[i])
}

#[cfg(test)]
mod tests {
    use verstak_core::{BoardId, ColumnId};

    use super::*;

    fn boards(names: &[(i64, &str)]) -> Vec<Board> {
        names
            .iter()
            .map(|(id, name)| Board {
                id: BoardId(*id),
                name: (*name).into(),
                open_tasks: 0,
            })
            .collect()
    }

    fn columns(names: &[&str]) -> Vec<Column> {
        names
            .iter()
            .enumerate()
            .map(|(i, name)| Column {
                id: ColumnId(10 + i as i64),
                board_id: BoardId(1),
                name: (*name).into(),
                is_done: false,
            })
            .collect()
    }

    #[test]
    fn board_by_number_name_case_and_prefix() {
        let all = boards(&[(1, "Работа"), (2, "Дом")]);
        assert_eq!(board(&all, Some("2"), None).unwrap().name, "Дом");
        assert_eq!(board(&all, Some("работа"), None).unwrap().name, "Работа");
        assert_eq!(board(&all, Some("До"), None).unwrap().name, "Дом");
    }

    #[test]
    fn ambiguous_prefix_lists_options() {
        let all = boards(&[(1, "Работа"), (2, "Разное")]);
        let error = board(&all, Some("Ра"), None).unwrap_err();
        assert_eq!(error.code, 2);
        assert!(error.message.contains("1 «Работа»"), "{}", error.message);
        assert!(error.message.contains("2 «Разное»"), "{}", error.message);
    }

    #[test]
    fn exact_name_beats_prefix() {
        let all = boards(&[(1, "Дом"), (2, "Домашние дела")]);
        assert_eq!(board(&all, Some("дом"), None).unwrap().id, BoardId(1));
    }

    #[test]
    fn missing_board_is_not_found_with_list() {
        let all = boards(&[(1, "Работа")]);
        let error = board(&all, Some("Игры"), None).unwrap_err();
        assert_eq!(error.code, 3);
        assert!(error.message.contains("Работа"));
    }

    #[test]
    fn default_board_rules() {
        let one = boards(&[(5, "Работа")]);
        assert_eq!(board(&one, None, None).unwrap().id, BoardId(5));

        let two = boards(&[(1, "Работа"), (2, "Дом")]);
        let error = board(&two, None, None).unwrap_err();
        assert_eq!(error.code, 2);
        assert!(error.message.contains("VERSTAK_BOARD"));
        assert_eq!(board(&two, None, Some("Дом")).unwrap().id, BoardId(2));
        assert_eq!(board(&two, Some("1"), Some("Дом")).unwrap().id, BoardId(1));
        assert_eq!(board(&two, None, Some("")).unwrap_err().code, 2);

        assert_eq!(board(&[], None, None).unwrap_err().code, 3);
    }

    #[test]
    fn numeric_name_is_found_when_no_id_matches() {
        let all = boards(&[(1, "2024"), (2, "Дом")]);
        // «2024» не совпадает ни с одним номером — ищем как имя.
        assert_eq!(board(&all, Some("2024"), None).unwrap().id, BoardId(1));
    }

    #[test]
    fn column_by_position_name_and_default() {
        let all = columns(&["Идеи", "В работе", "Готово"]);
        assert_eq!(column(&all, None).unwrap().name, "Идеи");
        assert_eq!(column(&all, Some("2")).unwrap().name, "В работе");
        assert_eq!(column(&all, Some("гото")).unwrap().name, "Готово");
        assert_eq!(column(&all, Some("9")).unwrap_err().code, 3);
    }
}
