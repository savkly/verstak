//! Первый запуск: доска «Личное» с задачей-знакомством.

use chrono::NaiveDateTime;
use verstak_core::{NewTask, Result, Store};

/// Настройка «знакомство уже показывали»: удалённое не должно возвращаться.
const FLAG: &str = "onboarded";

const BOARD_NAME: &str = "Личное";
const INBOX_NAME: &str = "Входящие";
const TASK_TITLE: &str = "Знакомство с Верстаком";

/// Текст задачи-знакомства.
pub(crate) const WELCOME_BODY: &str = "\
# Добро пожаловать

**Верстак** собирает задачи на досках, а чекбоксы со сроком превращает в напоминания.

- [ ] Отметьте этот пункт — он без срока
- [ ] Поставьте срок: в конце пункта напишите @ и дату, например «завтра 15:00»
";

/// Создаёт знакомство, если базу ещё не видели и в ней нет досок. Флаг ставится всегда, чтобы
/// удалённое пользователем не появилось снова.
pub(crate) fn seed_if_needed(store: &mut Store, now: NaiveDateTime) -> Result<()> {
    if store.setting(FLAG)?.is_some() {
        return Ok(());
    }
    if store.boards()?.is_empty() {
        let board = store.create_board(BOARD_NAME, &[])?;
        let view = store.board_view(board.id)?;
        let column = view
            .columns
            .iter()
            .find(|view| view.column.name == INBOX_NAME)
            .or(view.columns.first());
        if let Some(column) = column {
            store.create_task(
                &NewTask {
                    column_id: column.column.id,
                    title: TASK_TITLE.into(),
                    body: WELCOME_BODY.into(),
                    event_key: None,
                },
                now,
            )?;
        }
    }
    store.set_setting(FLAG, "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_has_two_checkboxes_and_hint() {
        let boxes: Vec<&str> = WELCOME_BODY
            .lines()
            .filter(|line| line.starts_with("- [ ] "))
            .collect();
        assert_eq!(boxes.len(), 2);
        assert!(boxes[1].contains('@'));
        // Первый чекбокс — без срока, второй не заканчивается разбираемым сроком.
        assert!(!boxes[0].contains('@'));
        assert!(!boxes[1].ends_with(char::is_numeric));
        assert!(WELCOME_BODY.starts_with("# "));
        assert!(WELCOME_BODY.contains("**"));
    }

    #[test]
    fn seeds_once_and_respects_deletion() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 21)
            .and_then(|date| date.and_hms_opt(10, 0, 0))
            .expect("время");
        let mut store = Store::open_in_memory().expect("база");
        seed_if_needed(&mut store, now).expect("первый запуск");
        let boards = store.boards().expect("доски");
        assert_eq!(boards.len(), 1);
        assert_eq!(boards[0].name, BOARD_NAME);
        assert_eq!(boards[0].open_tasks, 1);

        store.delete_board(boards[0].id).expect("удаление");
        seed_if_needed(&mut store, now).expect("второй запуск");
        assert!(store.boards().expect("доски").is_empty());
    }

    #[test]
    fn existing_boards_are_left_alone() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 21)
            .and_then(|date| date.and_hms_opt(10, 0, 0))
            .expect("время");
        let mut store = Store::open_in_memory().expect("база");
        store.create_board("Работа", &[]).expect("доска");
        seed_if_needed(&mut store, now).expect("запуск");
        assert_eq!(store.boards().expect("доски").len(), 1);
        assert_eq!(store.setting(FLAG).expect("флаг").as_deref(), Some("1"));
    }
}
