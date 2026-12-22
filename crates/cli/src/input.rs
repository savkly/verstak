//! Взаимодействие с человеком: окружение процесса, подтверждение, внешний редактор.

use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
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
/// Файл лежит во временном каталоге с правами 0600 и удаляется только после успешного сохранения
/// (`discard`). При любой ошибке после запуска редактора вызывающий оборачивает её в
/// [`EditSession::keep`]: файл остаётся, а в сообщении появляется его полный путь.
#[derive(Debug)]
pub struct EditSession {
    path: PathBuf,
}

impl EditSession {
    /// Записывает `initial` во временный файл и ждёт, пока редактор закроется.
    pub fn run(env: &Env, initial: &str, suffix: &str) -> Res<(Self, String)> {
        use std::os::unix::fs::OpenOptionsExt;
        use std::sync::atomic::{AtomicU32, Ordering};

        if !env.stdin_tty {
            return Err(CliError::invalid(
                "Редактор можно открыть только в терминале. Укажите --title, --body или --body-file.",
            ));
        }
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let editor = env.editor.clone().unwrap_or_else(|| "vi".to_string());
        let path = std::env::temp_dir().join(format!(
            "verstak-{}-{}{suffix}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(initial.as_bytes())?;
        drop(file);
        let session = Self { path };
        // Как в git: редактор вставляется в текст скрипта, поэтому кавычки и аргументы
        // («"/путь с пробелами/ed" -w») разбирает sh, а файл приходит в "$@".
        let status = Command::new("sh")
            .arg("-c")
            .arg(format!("{editor} \"$@\""))
            .arg("verstak")
            .arg(&session.path)
            .status();
        let status = match status {
            Ok(status) => status,
            Err(error) => {
                session.discard();
                return Err(CliError::internal(format!(
                    "Не удалось запустить редактор «{editor}»: {error}"
                )));
            }
        };
        let text = match std::fs::read_to_string(&session.path) {
            Ok(text) => text,
            Err(error) => {
                return Err(session.keep(CliError::internal(format!(
                    "Не удалось прочитать файл после редактора: {error}"
                ))));
            }
        };
        if !status.success() {
            if text == initial {
                session.discard();
                return Err(CliError::new(
                    "cancelled",
                    format!("Редактор «{editor}» закрыт с ошибкой — правка отменена."),
                    crate::error::EXIT_FAILURE,
                ));
            }
            return Err(session.keep(CliError::internal(format!(
                "Редактор «{editor}» завершился с ошибкой — изменения не применены."
            ))));
        }
        Ok((session, text))
    }

    /// Путь к файлу с правкой.
    #[cfg(test)]
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Дописывает к ошибке путь к файлу и оставляет файл на месте.
    pub fn keep(&self, mut error: CliError) -> CliError {
        error.message = format!(
            "{} Ваш текст сохранён в файле {}.",
            error.message,
            self.path.display()
        );
        error
    }

    /// Удаляет временный файл.
    pub fn discard(&self) {
        // Временный файл мог уже исчезнуть; больше сделать нечего.
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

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

    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn with_editor(command: String) -> Env {
        Env {
            board: None,
            stdin_tty: true,
            editor: Some(command),
        }
    }

    #[test]
    fn editor_with_quotes_and_args_gets_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("dir with space");
        std::fs::create_dir(&sub).unwrap();
        let ed = script(
            &sub,
            "my editor.sh",
            "[ \"$1\" = --flag ] && shift\necho added >> \"$1\"",
        );
        let env = with_editor(format!("\"{}\" --flag", ed.display()));
        let (session, text) = EditSession::run(&env, "start\n", ".md").unwrap();
        assert_eq!(text, "start\nadded\n");
        let mode = std::fs::metadata(session.path()).unwrap();
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(mode.permissions().mode() & 0o777, 0o600);
        session.discard();
        assert!(!session.path().exists());
    }

    #[test]
    fn failed_editor_without_changes_cancels_and_removes_file() {
        let dir = tempfile::tempdir().unwrap();
        let ed = script(dir.path(), "ed.sh", "exit 1");
        let error =
            EditSession::run(&with_editor(ed.display().to_string()), "x", ".md").unwrap_err();
        assert_eq!(error.kind, "cancelled");
        assert!(!error.message.contains("verstak-"), "{}", error.message);
    }

    #[test]
    fn failed_editor_with_changes_keeps_file_and_names_path() {
        let dir = tempfile::tempdir().unwrap();
        let ed = script(dir.path(), "ed.sh", "echo typed >> \"$1\"\nexit 3");
        let error =
            EditSession::run(&with_editor(ed.display().to_string()), "x\n", ".md").unwrap_err();
        let path = error
            .message
            .split("в файле ")
            .nth(1)
            .unwrap()
            .trim_end_matches('.');
        assert!(Path::new(path).is_absolute(), "{}", error.message);
        assert_eq!(std::fs::read_to_string(path).unwrap(), "x\ntyped\n");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn keep_appends_path_and_leaves_file() {
        let dir = tempfile::tempdir().unwrap();
        let ed = script(dir.path(), "ed.sh", "true");
        let (session, _) =
            EditSession::run(&with_editor(ed.display().to_string()), "x", ".md").unwrap();
        let error = session.keep(CliError::invalid("Плохо."));
        assert!(
            error
                .message
                .contains(&session.path().display().to_string())
        );
        assert!(session.path().exists());
        session.discard();
    }

    #[test]
    fn editor_needs_terminal() {
        let error = EditSession::run(&env(false), "x", ".md").err();
        assert_eq!(error.map(|e| e.code), Some(2));
    }
}
