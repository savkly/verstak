//! Чекбоксы, «Сегодня» и снимки синхронизации через публичный API хранилища.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use verstak_core::gateway::ReminderState;
use verstak_core::{ColumnId, Due, ItemId, NewColumn, NewTask, Store, Task, TaskPatch};

fn date(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).expect("валидная дата")
}

fn now() -> NaiveDateTime {
    date(21).and_hms_opt(10, 0, 0).expect("время")
}

fn due(day: u32, time: Option<(u32, u32)>) -> Due {
    Due {
        date: date(day),
        time: time.and_then(|(h, m)| NaiveTime::from_hms_opt(h, m, 0)),
    }
}

fn setup() -> (Store, ColumnId, ColumnId) {
    let mut store = Store::open_in_memory().expect("база");
    let board = store.create_board("Дом", &[]).expect("доска");
    let view = store.board_view(board.id).expect("вид");
    (store, view.columns[0].column.id, view.columns[2].column.id)
}

fn task(store: &mut Store, column: ColumnId, title: &str, body: &str) -> Task {
    store
        .create_task(
            &NewTask {
                column_id: column,
                title: title.into(),
                body: body.into(),
                event_key: None,
            },
            now(),
        )
        .expect("задача")
}

fn set_body(store: &mut Store, task: &Task, body: &str) -> Task {
    store
        .update_task(
            task.id,
            &TaskPatch {
                title: None,
                body: Some(body.into()),
            },
            None,
            now(),
        )
        .expect("правка")
}

fn ids(store: &Store, task: &Task) -> Vec<(ItemId, String)> {
    store
        .items(task.id)
        .expect("чекбоксы")
        .into_iter()
        .map(|i| (i.id, i.text))
        .collect()
}

fn link(store: &mut Store, item: ItemId, reminder: &str, title: &str, due: Option<Due>) {
    store
        .link_reminder(
            item,
            reminder,
            &ReminderState {
                title: title.into(),
                due,
                done: false,
            },
        )
        .expect("связь");
}

fn sync_item(store: &Store, id: ItemId) -> verstak_core::store::SyncItem {
    store
        .sync_items()
        .expect("sync_items")
        .into_iter()
        .find(|i| i.id == id)
        .expect("чекбокс в sync_items")
}

#[test]
fn items_are_indexed_on_create() {
    let (mut store, col, _) = setup();
    let t = task(
        &mut store,
        col,
        "Дела",
        "Текст\n- [ ] первое\n- [x] второе @2026-12-25 15:00\n",
    );
    let items = store.items(t.id).expect("чекбоксы");
    assert_eq!(items.len(), 2);
    assert_eq!(
        (items[0].line, items[0].done, items[0].due),
        (1, false, None)
    );
    assert_eq!(items[1].line, 2);
    assert!(items[1].done);
    assert_eq!(items[1].due, Some(due(25, Some((15, 0)))));
}

#[test]
fn item_ids_survive_edit_insert_above_and_reorder() {
    let (mut store, col, _) = setup();
    let t = task(
        &mut store,
        col,
        "Т",
        "- [ ] молоко\n- [ ] хлеб\n- [ ] сыр\n",
    );
    let before = ids(&store, &t);

    // Правка текста.
    let t = set_body(
        &mut store,
        &t,
        "- [ ] молоко\n- [ ] хлеб бородинский\n- [ ] сыр\n",
    );
    let after = ids(&store, &t);
    assert_eq!(after[0].0, before[0].0);
    assert_eq!(after[1].0, before[1].0, "правка текста сохраняет id");
    assert_eq!(after[2].0, before[2].0);

    // Вставка строки выше.
    let t = set_body(
        &mut store,
        &t,
        "- [ ] новое\n- [ ] молоко\n- [ ] хлеб бородинский\n- [ ] сыр\n",
    );
    let after = ids(&store, &t);
    assert_eq!(after.len(), 4);
    assert_eq!(after[1].0, before[0].0);
    assert_eq!(after[2].0, before[1].0);
    assert_eq!(after[3].0, before[2].0);
    assert!(!before.iter().any(|(id, _)| *id == after[0].0));
    let new_id = after[0].0;

    // Перестановка.
    let t = set_body(
        &mut store,
        &t,
        "- [ ] сыр\n- [ ] молоко\n- [ ] хлеб бородинский\n- [ ] новое\n",
    );
    let after = ids(&store, &t);
    assert_eq!(after[0].0, before[2].0);
    assert_eq!(after[1].0, before[0].0);
    assert_eq!(after[2].0, before[1].0);
    assert_eq!(after[3].0, new_id);
    let lines: Vec<_> = store
        .items(t.id)
        .expect("чекбоксы")
        .iter()
        .map(|i| i.line)
        .collect();
    assert_eq!(lines, [0, 1, 2, 3]);
}

#[test]
fn reminder_link_survives_reindex_and_removed_line_leaves_tombstone() {
    let (mut store, col, _) = setup();
    let t = task(
        &mut store,
        col,
        "Т",
        "- [ ] а @2026-12-25\n- [ ] б @2026-12-26\n",
    );
    let items = store.items(t.id).expect("чекбоксы");
    link(&mut store, items[0].id, "R-A", "а", items[0].due);
    link(&mut store, items[1].id, "R-B", "б", items[1].due);

    let t = set_body(
        &mut store,
        &t,
        "Вступление\n- [ ] а @2026-12-25\n- [ ] б @2026-12-26\n",
    );
    assert_eq!(
        sync_item(&store, items[0].id).link.map(|l| l.reminder_id),
        Some("R-A".into())
    );
    assert!(store.tombstones().expect("tombstones").is_empty());

    set_body(&mut store, &t, "Вступление\n- [ ] а @2026-12-25\n");
    assert_eq!(store.tombstones().expect("tombstones"), ["R-B"]);
}

#[test]
fn unlink_does_not_create_tombstone_and_keeps_suppressed_due() {
    let (mut store, col, _) = setup();
    let t = task(&mut store, col, "Т", "- [ ] а @2026-12-25\n");
    let item = store.items(t.id).expect("чекбоксы")[0].id;
    link(&mut store, item, "R1", "а", Some(due(25, None)));
    store
        .unlink_reminder(item, Some(due(25, None)))
        .expect("отвязка");
    assert!(store.tombstones().expect("tombstones").is_empty());
    let got = sync_item(&store, item);
    assert!(got.link.is_none());
    assert_eq!(got.suppressed_due, Some(due(25, None)));

    // Повторная связь снимает запрет.
    link(&mut store, item, "R2", "а", Some(due(25, None)));
    assert_eq!(sync_item(&store, item).suppressed_due, None);
}

#[test]
fn set_item_done_rewrites_markdown_and_bumps_revision() {
    let (mut store, col, _) = setup();
    let t = task(
        &mut store,
        col,
        "Т",
        "Текст\n  - [ ] **жирный** @2026-12-25\n",
    );
    let item = store.items(t.id).expect("чекбоксы")[0].id;
    let updated = store.set_item_done(item, true, now()).expect("галочка");
    assert_eq!(updated.body, "Текст\n  - [x] **жирный** @2026-12-25\n");
    assert_eq!(updated.revision, t.revision + 1);
    assert!(store.items(t.id).expect("чекбоксы")[0].done);
    let again = store.set_item_done(item, true, now()).expect("повтор");
    assert_eq!(
        again.revision, updated.revision,
        "без изменений ревизия не растёт"
    );
    let undone = store.set_item_done(item, false, now()).expect("снять");
    assert_eq!(undone.body, t.body);
}

#[test]
fn agenda_orders_by_due_and_skips_done_items_and_done_columns() {
    let (mut store, col, done_col) = setup();
    task(
        &mut store,
        col,
        "Первая",
        "- [ ] без времени @2026-12-22\n- [ ] **утро** @2026-12-22 09:00\n- [x] сделано @2026-12-20\n- [ ] далеко @2026-12-30\n",
    );
    task(
        &mut store,
        col,
        "Вторая",
        "- [ ] вчера @2026-12-20\n- [ ] вечер @2026-12-22 18:30\n- [ ] без срока\n",
    );
    task(
        &mut store,
        done_col,
        "Архив",
        "- [ ] в готово @2026-12-21\n",
    );

    let agenda = store.agenda(date(22)).expect("агенда");
    let got: Vec<_> = agenda
        .iter()
        .map(|a| (a.text.as_str(), a.task_title.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("вчера", "Вторая"),
            ("утро", "Первая"),
            ("вечер", "Вторая"),
            ("без времени", "Первая"),
        ]
    );
    assert_eq!(agenda[0].board_name, "Дом");
    assert_eq!(agenda[1].due, due(22, Some((9, 0))));
}

#[test]
fn board_card_summary_counts_items_and_next_due() {
    let (mut store, col, _) = setup();
    let t = task(
        &mut store,
        col,
        "Т",
        "- [x] а @2026-12-19\n- [ ] б @2026-12-23\n- [ ] в @2026-12-22 10:00\n- [ ] г\n",
    );
    let board = store.boards().expect("доски")[0].id;
    let card = store.board_view(board).expect("вид").columns[0].cards[0].clone();
    assert_eq!(card.id, t.id);
    assert_eq!((card.items_total, card.items_done), (4, 1));
    assert_eq!(card.next_due, Some(due(22, Some((10, 0)))));
}

#[test]
fn deleting_column_with_tasks_via_board_is_covered_by_cascade() {
    let (mut store, col, _) = setup();
    let board = store.boards().expect("доски")[0].id;
    store
        .create_column(
            board,
            &NewColumn {
                name: "Ещё".into(),
                is_done: false,
            },
        )
        .expect("колонка");
    task(&mut store, col, "Т", "- [ ] а @2026-12-25\n");
    assert_eq!(store.agenda(date(31)).expect("агенда").len(), 1);
    store.delete_board(board).expect("доска");
    assert!(store.agenda(date(31)).expect("агенда").is_empty());
}

// ---- apply_remote ----------------------------------------------------------------------

fn linked(body: &str, remote_title: &str) -> (Store, Task, ItemId) {
    let (mut store, col, _) = setup();
    let t = task(&mut store, col, "Т", body);
    let item = store.items(t.id).expect("чекбоксы")[0].clone();
    link(&mut store, item.id, "R1", remote_title, item.due);
    (store, t, item.id)
}

#[test]
fn apply_remote_due_and_done_keep_markup() {
    let (mut store, _, item) = linked(
        "- [ ] **Позвонить** Ане @2026-12-25 15:00\n",
        "Позвонить Ане",
    );
    let remote = ReminderState {
        title: "Позвонить Ане".into(),
        due: Some(due(26, Some((9, 30)))),
        done: true,
    };
    let task = store
        .apply_remote(item, &remote, now())
        .expect("применение");
    assert_eq!(task.body, "- [x] **Позвонить** Ане @2026-12-26 09:30\n");
    let got = sync_item(&store, item);
    assert_eq!(got.link.expect("связь").synced, got.local.clone());
    assert_eq!(got.local.title, "Позвонить Ане");
    assert!(got.local.done);
}

#[test]
fn apply_remote_can_clear_due() {
    let (mut store, _, item) = linked("- [ ] дело @2026-12-25\n", "дело");
    let remote = ReminderState {
        title: "дело".into(),
        due: None,
        done: false,
    };
    let task = store
        .apply_remote(item, &remote, now())
        .expect("применение");
    assert_eq!(task.body, "- [ ] дело\n");
    assert_eq!(store.items(task.id).expect("чекбоксы")[0].id, item);
}

#[test]
fn apply_remote_new_title_flattens_newlines_and_updates_snapshot() {
    let (mut store, t, item) = linked("- [ ] **старое** @2026-12-25\n", "старое");
    let remote = ReminderState {
        title: "  Новое\nимя  ".into(),
        due: Some(due(25, None)),
        done: false,
    };
    let task = store
        .apply_remote(item, &remote, now())
        .expect("применение");
    assert_eq!(task.body, "- [ ] Новое имя @2026-12-25\n");
    assert_eq!(task.revision, t.revision + 1);
    let got = sync_item(&store, item);
    assert_eq!(got.local.title, "Новое имя");
    // Снимок равен локальному состоянию: следующая синхронизация ничего не отправит и не заберёт.
    assert_eq!(got.link.expect("связь").synced, got.local);
    assert_eq!(store.items(t.id).expect("чекбоксы")[0].id, item);
}

#[test]
fn apply_remote_ignores_empty_title_and_noop_keeps_revision() {
    let (mut store, t, item) = linked("- [ ] **жирно** @2026-12-25\n", "жирно");
    let remote = ReminderState {
        title: " \n ".into(),
        due: Some(due(25, None)),
        done: false,
    };
    let task = store
        .apply_remote(item, &remote, now())
        .expect("применение");
    assert_eq!(task.body, t.body);
    assert_eq!(task.revision, t.revision);

    let same = ReminderState {
        title: "жирно".into(),
        due: Some(due(25, None)),
        done: false,
    };
    let task = store.apply_remote(item, &same, now()).expect("применение");
    assert_eq!(task.revision, t.revision);
}

#[test]
fn apply_remote_requires_link() {
    let (mut store, col, _) = setup();
    let t = task(&mut store, col, "Т", "- [ ] дело\n");
    let item = store.items(t.id).expect("чекбоксы")[0].id;
    let remote = ReminderState {
        title: "дело".into(),
        due: None,
        done: true,
    };
    assert!(store.apply_remote(item, &remote, now()).is_err());
}

#[test]
fn item_due_is_set_and_cleared_in_markdown() {
    let mut store = Store::open_in_memory().unwrap();
    let board = store.create_board("Работа", &[]).unwrap();
    let column_id = store.board_view(board.id).unwrap().columns[0].column.id;
    let task = store
        .create_task(
            &NewTask {
                column_id,
                title: "Отчёт".into(),
                body: "- [ ] **Цифры**\n- [ ] Текст\n".into(),
                event_key: None,
            },
            now(),
        )
        .unwrap();
    let id = store.items(task.id).unwrap()[0].id;
    let due = "2026-12-25 15:00".parse().unwrap();

    let task = store.set_item_due(id, Some(due), now()).unwrap();
    assert_eq!(
        task.body,
        "- [ ] **Цифры** @2026-12-25 15:00\n- [ ] Текст\n"
    );
    assert_eq!(store.item(id).unwrap().due, Some(due));

    let task = store.set_item_due(id, None, now()).unwrap();
    assert_eq!(task.body, "- [ ] **Цифры**\n- [ ] Текст\n");
    assert!(store.item(ItemId(999)).is_err());
}
