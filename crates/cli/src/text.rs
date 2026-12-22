//! Работа с текстом задач: сроки, чекбоксы, дописывание markdown, чтение тела из файла.

use std::io::{IsTerminal, Read};

use chrono::NaiveDate;
use verstak_core::{Due, due};

use crate::error::{CliError, Res};

/// Срок из командной строки: сначала `2026-12-25 15:00`, затем «завтра 15:00».
pub fn parse_due(input: &str, today: NaiveDate) -> Res<Due> {
    let input = input.trim();
    if let Ok(parsed) = input.parse::<Due>() {
        return Ok(parsed);
    }
    due::parse_human(input, today).ok_or_else(|| {
        CliError::invalid(format!(
            "Не удалось разобрать срок «{input}». Примеры: завтра 15:00, 25.12, пт, через 3 дня, 2026-12-25."
        ))
    })
}

/// Строка чекбокса: `- [ ] текст @срок`. Переводы строк в тексте заменяются пробелами.
pub fn checkbox_line(text: &str, due: Option<&Due>) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match due {
        Some(due) => format!("- [ ] {one_line} @{due}"),
        None => format!("- [ ] {one_line}"),
    }
}

/// Читает текст из строки, файла или (`-`) стандартного ввода.
pub fn read_body(inline: Option<&str>, file: Option<&str>) -> Res<Option<String>> {
    match (inline, file) {
        (Some(text), _) => Ok(Some(text.to_string())),
        (None, Some(path)) => read_source(path).map(Some),
        (None, None) => Ok(None),
    }
}

/// Читает файл по пути или стандартный ввод при `-`.
pub fn read_source(path: &str) -> Res<String> {
    if path == "-" {
        if std::io::stdin().is_terminal() {
            return Err(CliError::invalid(
                "Текст нужно передать через pipe или файл: стандартный ввод — терминал.",
            ));
        }
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    std::fs::read_to_string(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => CliError::not_found(format!("Файл «{path}» не найден.")),
        _ => CliError::internal(format!("Не удалось прочитать файл «{path}»: {error}")),
    })
}

/// Заголовок без лишних пробелов; пустой не годится.
pub fn clean_title(title: &str) -> Res<String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(CliError::invalid("Заголовок не может быть пустым."));
    }
    Ok(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_line_is_single_line_with_due() {
        let due = Due {
            date: NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(),
            time: chrono::NaiveTime::from_hms_opt(15, 0, 0),
        };
        assert_eq!(
            checkbox_line("Позвонить\nАне", Some(&due)),
            "- [ ] Позвонить Ане @2026-12-25 15:00"
        );
        assert_eq!(checkbox_line("Дело", None), "- [ ] Дело");
    }

    #[test]
    fn title_is_trimmed_and_required() {
        assert_eq!(clean_title("  Купить   хлеб ").unwrap(), "Купить хлеб");
        assert!(clean_title("   ").is_err());
    }
}
