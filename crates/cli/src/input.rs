//! Взаимодействие с человеком: окружение процесса, подтверждение, внешний редактор.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{CliError, Res};

/// Что процесс знает о своём окружении. Определяется один раз в `main`.
#[derive(Debug, Clone)]
pub struct Env {
    /// Значение `VERSTAK_BOARD`.
    pub board: Option<String>,
    /// Стандартный ввод — терминал.
    pub stdin_tty: bool,
    /// Редактор из `VISUAL` или `EDITOR`.
    pub editor: Option<String>,
}

impl Env {
    /// Читает окружение процесса.
    pub fn detect() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        Self {
            board: var("VERSTAK_BOARD"),
            stdin_tty: std::io::stdin().is_terminal(),
            editor: var("VISUAL").or_else(|| var("EDITOR")),
        }
    }
}

/// Понимает ответ «д», «да», «y», «yes» (без учёта регистра).
pub fn is_yes(answer: &str) -> bool {
    matches!(
        answer.trim().to_lowercase().as_str(),
        "д" | "да" | "y" | "yes"
    )
}

/// Подтверждение опасного действия.
///
/// `--yes` пропускает вопрос; без терминала вопрос задать некому, поэтому нужен `--yes`.
pub fn confirm(env: &Env, yes: bool, question: &str) -> Res<()> {
    if yes {
        return Ok(());
    }
    if !env.stdin_tty {
        return Err(CliError::invalid(format!(
            "{question} Без терминала нужно подтвердить явно: добавьте --yes."
        )));
    }
    let mut stderr = std::io::stderr();
    // Вопрос уходит в stderr, чтобы не мешать выводу в pipe; сбой записи не критичен.
    let _ = write!(stderr, "{question} [д/Н] ");
    let _ = stderr.flush();
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    if is_yes(&answer) {
        Ok(())
    } else {
        Err(CliError::new(
            "cancelled",
            "Отменено.",
            crate::error::EXIT_FAILURE,
        ))
    }
}

/// Сеанс правки во внешнем редакторе.
///
/// Файл лежит во временном каталоге и удаляется только по явному `discard`: при конфликте
/// сохранения он остаётся, чтобы правка не пропала.
pub struct EditSession {
    path: PathBuf,
}

impl EditSession {
    /// Записывает `initial` во временный файл и ждёт, пока редактор закроется.
    pub fn run(env: &Env, initial: &str, suffix: &str) -> Res<(Self, String)> {
        if !env.stdin_tty {
            return Err(CliError::invalid(
                "Редактор можно открыть только в терминале. Укажите --title, --body или --body-file.",
            ));
        }
        let editor = env.editor.clone().unwrap_or_else(|| "vi".to_string());
        let path = std::env::temp_dir().join(format!("verstak-{}{suffix}", std::process::id()));
        std::fs::write(&path, initial)?;
        let session = Self { path };
        // Редактор запускается через sh: в $EDITOR допустимы аргументы («code -w»).
        let status = Command::new("sh")
            .arg("-c")
            .arg("exec $VERSTAK_EDITOR \"$1\"")
            .arg("sh")
            .arg(&session.path)
            .env("VERSTAK_EDITOR", &editor)
            .status()
            .map_err(|error| {
                CliError::internal(format!("Не удалось запустить «{editor}»: {error}"))
            })?;
        if !status.success() {
            session.discard();
            return Err(CliError::internal(format!(
                "Редактор «{editor}» завершился с ошибкой — изменения не сохранены."
            )));
        }
        let text = std::fs::read_to_string(&session.path)?;
        Ok((session, text))
    }

    /// Путь к файлу с правкой.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Удаляет временный файл.
    pub fn discard(&self) {
        // Временный файл мог уже исчезнуть; больше сделать нечего.
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(tty: bool) -> Env {
        Env {
            board: None,
            stdin_tty: tty,
            editor: None,
        }
    }

    #[test]
    fn yes_answers() {
        for answer in ["д", "Да\n", "y", "YES"] {
            assert!(is_yes(answer), "{answer}");
        }
        for answer in ["", "н", "нет", "no", "\n"] {
            assert!(!is_yes(answer), "{answer}");
        }
    }

    #[test]
    fn confirm_without_terminal_requires_yes() {
        let error = confirm(&env(false), false, "Удалить?").unwrap_err();
        assert_eq!(error.code, 2);
        assert!(error.message.contains("--yes"));
        assert!(confirm(&env(false), true, "Удалить?").is_ok());
    }

    #[test]
    fn editor_needs_terminal() {
        let error = EditSession::run(&env(false), "x", ".md").err();
        assert_eq!(error.map(|e| e.code), Some(2));
    }
}
