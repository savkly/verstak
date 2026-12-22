//! Нативное окно с сообщением до запуска интерфейса — через `osascript`, без зависимостей.

use std::process::Command;

const TITLE: &str = "Верстак";

/// Аргументы `osascript`. Сообщение передаётся отдельным аргументом (`argv`), а не подставляется
/// в текст скрипта, поэтому кавычки и переводы строк в нём ничего не ломают.
fn osascript_args(title: &str, message: &str) -> Vec<String> {
    [
        "-e",
        "on run argv",
        "-e",
        "display dialog (item 2 of argv) with title (item 1 of argv) buttons {\"Закрыть\"} default button 1 with icon caution",
        "-e",
        "end run",
        title,
        message,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Показывает сообщение и ждёт, пока его закроют.
pub(crate) fn show(message: &str) {
    let shown = Command::new("/usr/bin/osascript")
        .args(osascript_args(TITLE, message))
        .output();
    // Если показать окно не вышло, остаётся только stderr.
    if !matches!(&shown, Ok(output) if output.status.success()) {
        eprintln!("{TITLE}: {message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_is_passed_as_argument_not_script() {
        let nasty = "путь \"/x\" \\ 'y'\nвторая строка";
        let args = osascript_args("Верстак", nasty);
        assert_eq!(args.last().map(String::as_str), Some(nasty));
        assert!(
            args[..args.len() - 2]
                .iter()
                .all(|arg| !arg.contains(nasty))
        );
    }
}
