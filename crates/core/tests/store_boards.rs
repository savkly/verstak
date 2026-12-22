//! Хранилище через публичный API: базы, доски, колонки, задачи, шаблоны, поиск, замки.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{NaiveDate, NaiveDateTime};
use verstak_core::{
    BoardId, ColumnId, ColumnPatch, Error, NewColumn, NewTask, NewTemplate, Store, TaskId,
    TaskPatch, TemplatePatch,
};

fn now() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 21)
        .and_then(|d| d.and_hms_opt(10, 0, 0))
        .expect("валидная дата")
}

fn new_task(column_id: ColumnId, title: &str, body: &str) -> NewTask {
    NewTask {
        column_id,
        title: title.into(),
        body: body.into(),
        event_key: None,
    }
}

/// Доска со стандартными колонками: (доска, [Входящие, В работе, Готово]).
fn board(store: &mut Store, name: &str) -> (BoardId, Vec<ColumnId>) {
    let board = store.create_board(name, &[]).expect("доска");
    let view = store.board_view(board.id).expect("вид");
    (board.id, view.columns.iter().map(|c| c.column.id).collect())
}

fn titles(store: &Store, board: BoardId, column: ColumnId) -> Vec<String> {
    let view = store.board_view(board).expect("вид");
    view.columns
        .into_iter()
        .find(|c| c.column.id == column)
        .expect("колонка")
        .cards
        .into_iter()
        .map(|c| c.title)
        .collect()
}

fn add(store: &mut Store, column: ColumnId, title: &str) -> TaskId {
    store
        .create_task(&new_task(column, title, ""), now())
        .expect("задача")
        .id
}

fn user_version(path: &std::path::Path) -> i64 {
    rusqlite::Connection::open(path)
        .and_then(|c| c.query_row("PRAGMA user_version", [], |r| r.get(0)))
        .expect("user_version")
}

#[test]
fn migration_applies_once_and_data_survives_reopen() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("вложенный/каталог/verstak.db");
    {
        let mut store = Store::open(&path).expect("открытие");
        store.create_board("Дом", &[]).expect("доска");
        store.set_setting("k", "v").expect("настройка");
    }
    assert_eq!(user_version(&path), 1);
    let store = Store::open(&path).expect("повторное открытие");
    assert_eq!(user_version(&path), 1);
    let boards = store.boards().expect("доски");
    assert_eq!(boards.len(), 1);
    assert_eq!(boards[0].name, "Дом");
    assert_eq!(store.setting("k").expect("чтение"), Some("v".into()));
    assert_eq!(store.setting("нет").expect("чтение"), None);
}

#[test]
fn newer_database_is_refused_with_clear_error() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("v.db");
    drop(Store::open(&path).expect("открытие"));
    rusqlite::Connection::open(&path)
        .and_then(|c| c.pragma_update(None, "user_version", 99))
        .expect("версия");
    let err = Store::open(&path).expect_err("должна быть ошибка");
    assert!(matches!(err, Error::Invalid(_)), "{err:?}");
    assert!(err.to_string().contains("новой"), "{err}");
}

#[test]
fn concurrent_open_of_fresh_database_is_safe() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("race.db");
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(6));
    let handles: Vec<_> = (0..6)
        .map(|_| {
            let (path, barrier) = (path.clone(), barrier.clone());
            std::thread::spawn(move || {
                barrier.wait();
                Store::open(&path).map(|_| ())
            })
        })
        .collect();
    for handle in handles {
        handle.join().expect("поток").expect("открытие");
    }
    assert_eq!(user_version(&path), 1);
}

#[test]
fn board_defaults_trim_and_validation() {
    let mut store = Store::open_in_memory().expect("база");
    let board = store.create_board("  Работа  ", &[]).expect("доска");
    assert_eq!(board.name, "Работа");
    let view = store.board_view(board.id).expect("вид");
    let cols: Vec<_> = view
        .columns
        .iter()
        .map(|c| (c.column.name.as_str(), c.column.is_done))
        .collect();
    assert_eq!(
        cols,
        [("Входящие", false), ("В работе", false), ("Готово", true)]
    );
    assert!(matches!(
        store.create_board("   ", &[]),
        Err(Error::Invalid(_))
    ));
    let bad = [NewColumn {
        name: " ".into(),
        is_done: false,
    }];
    assert!(matches!(
        store.create_board("Х", &bad),
        Err(Error::Invalid(_))
    ));
    assert_eq!(store.boards().expect("доски").len(), 1, "ничего не создано");
    assert!(matches!(
        store.rename_board(board.id, "\t"),
        Err(Error::Invalid(_))
    ));
    assert_eq!(
        store.rename_board(board.id, " Новая ").expect("имя").name,
        "Новая"
    );
    assert!(matches!(
        store.rename_board(BoardId(999), "x"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn open_tasks_ignore_done_columns() {
    let mut store = Store::open_in_memory().expect("база");
    let (_, cols) = board(&mut store, "Д");
    add(&mut store, cols[0], "а");
    add(&mut store, cols[1], "б");
    add(&mut store, cols[2], "в");
    assert_eq!(store.boards().expect("доски")[0].open_tasks, 2);
}

#[test]
fn tasks_keep_dense_order_when_moved() {
    let mut store = Store::open_in_memory().expect("база");
    let (b, cols) = board(&mut store, "Д");
    let a = add(&mut store, cols[0], "a");
    let _b = add(&mut store, cols[0], "b");
    let c = add(&mut store, cols[0], "c");
    assert_eq!(titles(&store, b, cols[0]), ["a", "b", "c"]);

    store.move_task(c, cols[0], 0).expect("перенос");
    assert_eq!(titles(&store, b, cols[0]), ["c", "a", "b"]);
    store.move_task(c, cols[0], 99).expect("в конец");
    assert_eq!(titles(&store, b, cols[0]), ["a", "b", "c"]);
    store.move_task(a, cols[0], 1).expect("на место 1");
    assert_eq!(titles(&store, b, cols[0]), ["b", "a", "c"]);

    store.move_task(a, cols[1], 5).expect("в другую колонку");
    assert_eq!(titles(&store, b, cols[0]), ["b", "c"]);
    assert_eq!(titles(&store, b, cols[1]), ["a"]);
    // После переносов новая задача встаёт строго в конец.
    add(&mut store, cols[0], "d");
    assert_eq!(titles(&store, b, cols[0]), ["b", "c", "d"]);
    store.move_task(c, cols[1], 0).expect("перенос");
    assert_eq!(titles(&store, b, cols[1]), ["c", "a"]);

    let (other_board, other_cols) = board(&mut store, "Другая");
    store
        .move_task(a, other_cols[2], 0)
        .expect("на другую доску");
    assert_eq!(titles(&store, other_board, other_cols[2]), ["a"]);
    assert_eq!(store.task(a).expect("задача").board_id, other_board);
    assert_eq!(titles(&store, b, cols[1]), ["c"]);

    store.delete_task(c).expect("удаление");
    add(&mut store, cols[1], "e");
    assert_eq!(titles(&store, b, cols[1]), ["e"]);
    assert!(matches!(
        store.move_task(TaskId(999), cols[0], 0),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.move_task(a, ColumnId(999), 0),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn columns_move_update_and_delete_rules() {
    let mut store = Store::open_in_memory().expect("база");
    let (b, cols) = board(&mut store, "Д");
    let names = |s: &Store| -> Vec<String> {
        s.board_view(b)
            .expect("вид")
            .columns
            .into_iter()
            .map(|c| c.column.name)
            .collect()
    };
    store.move_column(cols[2], 0).expect("перенос");
    assert_eq!(names(&store), ["Готово", "Входящие", "В работе"]);
    store.move_column(cols[2], 50).expect("в конец");
    assert_eq!(names(&store), ["Входящие", "В работе", "Готово"]);

    let extra = store
        .create_column(
            b,
            &NewColumn {
                name: " Проверка ".into(),
                is_done: false,
            },
        )
        .expect("колонка");
    assert_eq!(extra.name, "Проверка");
    assert_eq!(names(&store).last().map(String::as_str), Some("Проверка"));

    let patched = store
        .update_column(
            extra.id,
            &ColumnPatch {
                name: Some("Ревью".into()),
                is_done: Some(true),
            },
        )
        .expect("правка");
    assert_eq!((patched.name.as_str(), patched.is_done), ("Ревью", true));
    assert!(matches!(
        store.update_column(
            extra.id,
            &ColumnPatch {
                name: Some("  ".into()),
                is_done: None
            }
        ),
        Err(Error::Invalid(_))
    ));

    add(&mut store, cols[0], "x");
    assert!(matches!(
        store.delete_column(cols[0]),
        Err(Error::Invalid(_))
    ));
    store.delete_column(extra.id).expect("пустая колонка");
    store.delete_column(cols[1]).expect("пустая колонка");
    store.delete_column(cols[2]).expect("пустая колонка");
    // Осталась одна, и она непустая — отказ; освободим и убедимся, что последнюю не удалить.
    let only = store.board_view(b).expect("вид").columns[0].column.id;
    let task = store.board_view(b).expect("вид").columns[0].cards[0].id;
    store.delete_task(task).expect("удаление задачи");
    let err = store.delete_column(only).expect_err("последняя колонка");
    assert!(matches!(err, Error::Invalid(_)), "{err:?}");
}

#[test]
fn update_task_revisions_and_conflicts() {
    let mut store = Store::open_in_memory().expect("база");
    let (_, cols) = board(&mut store, "Д");
    let task = store
        .create_task(&new_task(cols[0], "Заголовок", "текст"), now())
        .expect("задача");
    assert_eq!(task.revision, 1);

    let patch = TaskPatch {
        title: None,
        body: Some("новый".into()),
    };
    let t2 = store
        .update_task(task.id, &patch, Some(1), now())
        .expect("правка");
    assert_eq!((t2.revision, t2.body.as_str()), (2, "новый"));

    let stale = store.update_task(
        task.id,
        &TaskPatch {
            title: Some("Другой".into()),
            body: None,
        },
        Some(1),
        now(),
    );
    assert!(matches!(stale, Err(Error::Conflict)), "{stale:?}");
    assert_eq!(store.task(task.id).expect("задача").title, "Заголовок");

    // Ничего не изменилось — ревизия на месте, даже если заголовок прислан с пробелами.
    let same = store
        .update_task(
            task.id,
            &TaskPatch {
                title: Some(" Заголовок ".into()),
                body: Some("новый".into()),
            },
            Some(2),
            now(),
        )
        .expect("без изменений");
    assert_eq!(same.revision, 2);
    let none = store
        .update_task(task.id, &TaskPatch::default(), None, now())
        .expect("пустой патч");
    assert_eq!(none.revision, 2);

    let blank = store.update_task(
        task.id,
        &TaskPatch {
            title: Some("  \n".into()),
            body: None,
        },
        None,
        now(),
    );
    assert!(matches!(blank, Err(Error::Invalid(_))), "{blank:?}");
    assert!(matches!(
        store.create_task(&new_task(cols[0], " ", ""), now()),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(store.task(TaskId(404)), Err(Error::NotFound(_))));
}

#[test]
fn event_tasks_map_and_unique_key() {
    let mut store = Store::open_in_memory().expect("база");
    let (_, cols) = board(&mut store, "Д");
    let mut new = new_task(cols[0], "Встреча", "");
    new.event_key = Some("ev#1".into());
    let task = store.create_task(&new, now()).expect("задача");
    let map = store.event_tasks().expect("карта");
    assert_eq!(map.get("ev#1"), Some(&task.id));
    assert!(store.create_task(&new, now()).is_err());
    let card = &store
        .board_view(store.boards().expect("доски")[0].id)
        .expect("вид")
        .columns[0]
        .cards[0];
    assert!(card.from_event);
}

#[test]
fn only_one_default_template_per_board() {
    let mut store = Store::open_in_memory().expect("база");
    let (b1, _) = board(&mut store, "Одна");
    let (b2, _) = board(&mut store, "Две");
    let mk = |store: &mut Store, board_id, name: &str, is_default| {
        store
            .create_template(&NewTemplate {
                board_id,
                name: name.into(),
                body: "- [ ] {{дата}}".into(),
                is_default,
            })
            .expect("шаблон")
    };
    let t1 = mk(&mut store, b1, "  яблоко ", true);
    assert_eq!(t1.name, "яблоко");
    let t2 = mk(&mut store, b1, "Арбуз", true);
    let other = mk(&mut store, b2, "Чужой", true);
    assert!(!store.template(t1.id).expect("шаблон").is_default);
    assert!(store.template(t2.id).expect("шаблон").is_default);
    assert!(store.template(other.id).expect("шаблон").is_default);

    let back = store
        .update_template(
            t1.id,
            &TemplatePatch {
                is_default: Some(true),
                ..TemplatePatch::default()
            },
        )
        .expect("правка");
    assert!(back.is_default);
    let defaults: Vec<_> = store
        .templates(b1)
        .expect("шаблоны")
        .into_iter()
        .filter(|t| t.is_default)
        .collect();
    assert_eq!(defaults.len(), 1);
    assert_eq!(defaults[0].id, t1.id);
    // По названию без учёта регистра: «Арбуз» раньше «яблоко».
    let names: Vec<_> = store
        .templates(b1)
        .expect("шаблоны")
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(names, ["Арбуз", "яблоко"]);

    assert!(matches!(
        store.update_template(
            t1.id,
            &TemplatePatch {
                name: Some(" ".into()),
                ..TemplatePatch::default()
            }
        ),
        Err(Error::Invalid(_))
    ));
    store.delete_template(t1.id).expect("удаление");
    assert!(matches!(
        store.delete_template(t1.id),
        Err(Error::NotFound(_))
    ));
    store.delete_board(b1).expect("доска");
    assert!(matches!(store.template(t2.id), Err(Error::NotFound(_))));
}

#[test]
fn search_is_case_insensitive_for_cyrillic_and_escapes_wildcards() {
    let mut store = Store::open_in_memory().expect("база");
    let (_, cols) = board(&mut store, "Дом");
    let first = store
        .create_task(&new_task(cols[0], "Купить ЁЛКУ", "и Мандарины"), now())
        .expect("задача");
    store
        .create_task(&new_task(cols[1], "Скидка 50% на всё", "a_b"), now())
        .expect("задача");
    store
        .create_task(&new_task(cols[1], "Скидка 5 рублей", "aXb"), now())
        .expect("задача");

    let hits = store.search("елку").expect("поиск");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].task_id, first.id);
    assert_eq!(
        (hits[0].board_name.as_str(), hits[0].column_name.as_str()),
        ("Дом", "Входящие")
    );
    assert_eq!(store.search("МАНДАРИН").expect("поиск").len(), 1);
    assert_eq!(store.search("ёлку").expect("поиск").len(), 1);
    assert_eq!(store.search("50%").expect("поиск").len(), 1);
    assert_eq!(store.search("a_b").expect("поиск").len(), 1);
    assert_eq!(store.search("%").expect("поиск").len(), 1);
    assert!(store.search("").expect("поиск").is_empty());
    assert!(store.search("   ").expect("поиск").is_empty());

    // Правка заголовка обновляет поисковый столбец.
    store
        .update_task(
            first.id,
            &TaskPatch {
                title: Some("Позвонить".into()),
                body: None,
            },
            None,
            now(),
        )
        .expect("правка");
    assert!(store.search("ёлк").expect("поиск").is_empty());
    assert_eq!(store.search("ПОЗВОН").expect("поиск").len(), 1);
}

#[test]
fn search_limit_and_recent_first() {
    let mut store = Store::open_in_memory().expect("база");
    let (_, cols) = board(&mut store, "Д");
    for i in 0..60 {
        let at = now() + chrono::Duration::minutes(i);
        store
            .create_task(&new_task(cols[0], &format!("дело {i}"), ""), at)
            .expect("задача");
    }
    let hits = store.search("дело").expect("поиск");
    assert_eq!(hits.len(), 50);
    assert_eq!(hits[0].title, "дело 59");
}

#[test]
fn data_version_changes_after_other_connection_writes() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("dv.db");
    let reader = Store::open(&path).expect("первое");
    let mut writer = Store::open(&path).expect("второе");
    let before = reader.data_version().expect("версия");
    assert_eq!(before, reader.data_version().expect("версия"));
    writer.create_board("Новая", &[]).expect("доска");
    assert_ne!(before, reader.data_version().expect("версия"));
    assert_eq!(reader.boards().expect("доски").len(), 1);
}

#[test]
fn sync_lock_is_exclusive_for_files_and_free_in_memory() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("lock.db");
    let first = Store::open(&path).expect("первое");
    let second = Store::open(&path).expect("второе");
    let guard = first.try_sync_lock().expect("замок").expect("свободен");
    assert!(second.try_sync_lock().expect("замок").is_none());
    assert!(first.try_sync_lock().expect("замок").is_none());
    drop(guard);
    assert!(second.try_sync_lock().expect("замок").is_some());

    let memory = Store::open_in_memory().expect("память");
    assert!(memory.try_sync_lock().expect("замок").is_some());
}

#[test]
fn deleting_task_column_or_board_leaves_tombstones() {
    use verstak_core::gateway::ReminderState;
    let mut store = Store::open_in_memory().expect("база");
    let (b, cols) = board(&mut store, "Д");
    let mut ids = Vec::new();
    for (n, col) in [cols[0], cols[1], cols[2]].into_iter().enumerate() {
        let task = store
            .create_task(
                &new_task(col, &format!("з{n}"), "- [ ] шаг @2026-12-25"),
                now(),
            )
            .expect("задача");
        let item = store.items(task.id).expect("чекбоксы")[0].id;
        let state = ReminderState {
            title: "шаг".into(),
            due: store.items(task.id).expect("чекбоксы")[0].due,
            done: false,
        };
        store
            .link_reminder(item, &format!("R{n}"), &state)
            .expect("связь");
        ids.push(task.id);
    }
    assert!(store.tombstones().expect("tombstones").is_empty());

    store.delete_task(ids[0]).expect("удаление задачи");
    assert_eq!(store.tombstones().expect("tombstones"), ["R0"]);

    // Каскад от доски: колонки, задачи и чекбоксы уходят разом, триггер срабатывает.
    store.delete_board(b).expect("удаление доски");
    assert_eq!(store.tombstones().expect("tombstones"), ["R0", "R1", "R2"]);
    store.clear_tombstone("R1").expect("очистка");
    assert_eq!(store.tombstones().expect("tombstones"), ["R0", "R2"]);
}

#[test]
fn delete_column_with_tasks_removes_tasks_leaves_tombstones_and_keeps_last() {
    use verstak_core::gateway::ReminderState;
    let mut store = Store::open_in_memory().expect("база");
    let (b, cols) = board(&mut store, "Д");
    let task = store
        .create_task(&new_task(cols[1], "з", "- [ ] шаг @2026-12-25"), now())
        .expect("задача");
    let item = store.items(task.id).expect("чекбоксы")[0].clone();
    let state = ReminderState {
        title: "шаг".into(),
        due: item.due,
        done: false,
    };
    store.link_reminder(item.id, "R1", &state).expect("связь");
    let keep = add(&mut store, cols[0], "остаётся");

    store.delete_column_with_tasks(cols[1]).expect("удаление");
    assert!(matches!(store.task(task.id), Err(Error::NotFound(_))));
    assert_eq!(store.tombstones().expect("tombstones"), ["R1"]);
    assert_eq!(store.board_view(b).expect("вид").columns.len(), 2);
    assert_eq!(store.task(keep).expect("задача").title, "остаётся");

    store.delete_column_with_tasks(cols[2]).expect("удаление");
    let err = store
        .delete_column_with_tasks(cols[0])
        .expect_err("последняя колонка");
    assert!(matches!(err, Error::Invalid(_)), "{err:?}");
    assert!(store.task(keep).is_ok(), "ничего не удалено");
}
