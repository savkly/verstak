//! Синхронизация с поддельными «Напоминаниями»: каждая строка таблицы из DESIGN.md.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use chrono::{NaiveDate, NaiveDateTime};
use verstak_core::gateway::{ReminderGateway, ReminderState};
use verstak_core::sync::sync;
use verstak_core::{
    ColumnId, Due, Error, NewTask, Result, Store, SyncReport, Task, TaskId, TaskPatch,
};

fn now() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 21)
        .unwrap()
        .and_hms_opt(9, 0, 0)
        .unwrap()
}

fn due(s: &str) -> Option<Due> {
    Some(s.parse().unwrap())
}

#[derive(Default)]
struct Fake {
    reminders: RefCell<BTreeMap<String, ReminderState>>,
    next: Cell<u32>,
    log: RefCell<Vec<String>>,
    /// Заголовки, создание которых падает.
    fail_create: RefCell<Vec<String>>,
}

impl Fake {
    fn titles(&self) -> Vec<String> {
        self.reminders
            .borrow()
            .values()
            .map(|r| r.title.clone())
            .collect()
    }
    fn only(&self) -> (String, ReminderState) {
        let map = self.reminders.borrow();
        assert_eq!(map.len(), 1, "{map:?}");
        let (k, v) = map.iter().next().unwrap();
        (k.clone(), v.clone())
    }
    fn set(&self, id: &str, f: impl FnOnce(&mut ReminderState)) {
        f(self.reminders.borrow_mut().get_mut(id).unwrap());
    }
}

impl ReminderGateway for Fake {
    fn fetch(&self, id: &str) -> Result<Option<ReminderState>> {
        Ok(self.reminders.borrow().get(id).cloned())
    }
    fn create(&self, state: &ReminderState, _notes: &str) -> Result<String> {
        if self.fail_create.borrow().contains(&state.title) {
            return Err(Error::External(format!(
                "не удалось создать «{}»",
                state.title
            )));
        }
        self.next.set(self.next.get() + 1);
        let id = format!("r{}", self.next.get());
        self.log
            .borrow_mut()
            .push(format!("create {}", state.title));
        self.reminders
            .borrow_mut()
            .insert(id.clone(), state.clone());
        Ok(id)
    }
    fn update(&self, id: &str, state: &ReminderState) -> Result<()> {
        self.log
            .borrow_mut()
            .push(format!("update {}", state.title));
        self.reminders.borrow_mut().insert(id.into(), state.clone());
        Ok(())
    }
    fn delete(&self, id: &str) -> Result<()> {
        self.log.borrow_mut().push(format!("delete {id}"));
        self.reminders.borrow_mut().remove(id);
        Ok(())
    }
}

struct World {
    store: Store,
    gateway: Fake,
    column: ColumnId,
}

fn world() -> World {
    let mut store = Store::open_in_memory().unwrap();
    let board = store.create_board("Работа", &[]).unwrap();
    let column = store.board_view(board.id).unwrap().columns[0].column.id;
    World {
        store,
        gateway: Fake::default(),
        column,
    }
}

impl World {
    fn task(&mut self, body: &str) -> Task {
        let new = NewTask {
            column_id: self.column,
            title: "Задача".into(),
            body: body.into(),
            event_key: None,
        };
        self.store.create_task(&new, now()).unwrap()
    }
    fn set_body(&mut self, id: TaskId, body: &str) {
        let patch = TaskPatch {
            body: Some(body.into()),
            ..Default::default()
        };
        self.store.update_task(id, &patch, None, now()).unwrap();
    }
    fn body(&self, id: TaskId) -> String {
        self.store.task(id).unwrap().body
    }
    fn sync(&mut self) -> SyncReport {
        sync(&mut self.store, &self.gateway, now()).unwrap()
    }
    /// Повторный запуск без изменений обязан быть пустым.
    fn assert_quiet(&mut self) {
        assert_eq!(self.sync(), SyncReport::default());
    }
}

fn report(f: impl FnOnce(&mut SyncReport)) -> SyncReport {
    let mut r = SyncReport::default();
    f(&mut r);
    r
}

#[test]
fn creates_reminder_for_open_checkbox_with_due() {
    let mut w = world();
    w.task("- [ ] Позвонить **Ане** @2026-12-25 15:00\n");
    assert_eq!(w.sync(), report(|r| r.created = 1));
    let (_, r) = w.gateway.only();
    assert_eq!(r.title, "Позвонить Ане");
    assert_eq!(r.due, due("2026-12-25 15:00"));
    assert!(!r.done);
    w.assert_quiet();
}

#[test]
fn done_unlinked_checkbox_creates_nothing() {
    let mut w = world();
    w.task("- [x] сделано @2026-12-25\n");
    w.assert_quiet();
    assert!(w.gateway.titles().is_empty());
}

#[test]
fn empty_text_creates_nothing() {
    let mut w = world();
    w.task("- [ ] @2026-12-25\n- [ ] без срока\n");
    w.assert_quiet();
    assert!(w.gateway.titles().is_empty());
}

#[test]
fn local_change_is_pushed() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25\n");
    w.sync();
    w.set_body(t.id, "- [x] a2 @2026-12-26 10:00\n");
    assert_eq!(w.sync(), report(|r| r.pushed = 1));
    let (_, r) = w.gateway.only();
    assert_eq!(
        r,
        ReminderState {
            title: "a2".into(),
            due: due("2026-12-26 10:00"),
            done: true
        }
    );
    w.assert_quiet();
}

#[test]
fn remote_change_is_pulled_into_markdown() {
    let mut w = world();
    let t = w.task("- [ ] **a** b @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.set(&id, |r| {
        r.done = true;
        r.due = due("2026-12-27 08:30");
    });
    assert_eq!(w.sync(), report(|r| r.pulled = 1));
    // Заголовок не менялся — разметка сохранилась.
    assert_eq!(w.body(t.id), "- [x] **a** b @2026-12-27 08:30\n");
    w.assert_quiet();

    w.gateway.set(&id, |r| r.title = "новое имя".into());
    assert_eq!(w.sync(), report(|r| r.pulled = 1));
    assert_eq!(w.body(t.id), "- [x] новое имя @2026-12-27 08:30\n");
    w.assert_quiet();
}

#[test]
fn both_sides_changed_the_same_way_only_refreshes_snapshot() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.set(&id, |r| r.done = true);
    w.set_body(t.id, "- [x] a @2026-12-25\n");
    w.assert_quiet();
    assert!(
        w.gateway
            .log
            .borrow()
            .iter()
            .all(|l| l.starts_with("create"))
    );
    w.assert_quiet();
}

#[test]
fn both_sides_changed_differently_local_wins() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.set(&id, |r| r.title = "удалённо".into());
    w.set_body(t.id, "- [ ] локально @2026-12-25\n");
    assert_eq!(w.sync(), report(|r| r.pushed = 1));
    assert_eq!(w.gateway.only().1.title, "локально");
    w.assert_quiet();
}

#[test]
fn removing_local_due_deletes_reminder_and_unlinks() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25\n");
    w.sync();
    w.set_body(t.id, "- [ ] a\n");
    assert_eq!(w.sync(), report(|r| r.deleted = 1));
    assert!(w.gateway.titles().is_empty());
    w.assert_quiet();
    // Срок вернули — напоминание создаётся заново (отписка не блокирует).
    w.set_body(t.id, "- [ ] a @2026-12-25\n");
    assert_eq!(w.sync(), report(|r| r.created = 1));
}

#[test]
fn removing_checkbox_deletes_reminder_via_tombstone() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25\n- [ ] b @2026-12-26\n");
    w.sync();
    w.set_body(t.id, "- [ ] b @2026-12-26\n");
    assert_eq!(w.sync(), report(|r| r.deleted = 1));
    assert_eq!(w.gateway.titles(), ["b"]);
    w.assert_quiet();

    w.store.delete_task(t.id).unwrap();
    assert_eq!(w.sync(), report(|r| r.deleted = 1));
    assert!(w.gateway.titles().is_empty());
    w.assert_quiet();
}

#[test]
fn due_removed_in_reminders_is_pulled_and_reminder_survives() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25 10:00\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.set(&id, |r| r.due = None);
    assert_eq!(w.sync(), report(|r| r.pulled = 1));
    assert_eq!(w.body(t.id), "- [ ] a\n");
    assert_eq!(w.gateway.titles(), ["a"]);
    // Ни сейчас, ни при следующих запусках напоминание не удаляется.
    w.assert_quiet();
    w.assert_quiet();
    assert_eq!(w.gateway.titles(), ["a"]);
    assert!(
        w.gateway
            .log
            .borrow()
            .iter()
            .all(|l| !l.starts_with("delete"))
    );
}

#[test]
fn user_deleted_reminder_unlinks_and_is_not_recreated_until_due_changes() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.reminders.borrow_mut().remove(&id);
    assert_eq!(w.sync(), report(|r| r.unlinked = 1));
    w.assert_quiet();
    w.assert_quiet();
    assert!(w.gateway.titles().is_empty());
    // Срок сменили — создаём снова.
    w.set_body(t.id, "- [ ] a @2026-12-28\n");
    assert_eq!(w.sync(), report(|r| r.created = 1));
    w.assert_quiet();
}

#[test]
fn tombstones_are_processed_before_checkboxes() {
    let mut w = world();
    let t = w.task("- [ ] old @2026-12-25\n- [ ] keep @2026-12-26\n");
    w.sync();
    w.set_body(
        t.id,
        "- [ ] keep @2026-12-26\n- [ ] brand new thing @2026-12-27\n",
    );
    w.gateway.log.borrow_mut().clear();
    assert_eq!(
        w.sync(),
        report(|r| {
            r.created = 1;
            r.deleted = 1;
        })
    );
    let log = w.gateway.log.borrow().clone();
    let delete = log.iter().position(|l| l.starts_with("delete")).unwrap();
    let create = log
        .iter()
        .position(|l| l == "create brand new thing")
        .unwrap();
    assert!(delete < create, "{log:?}");
    w.assert_quiet();
}

#[test]
fn error_on_one_item_does_not_stop_the_rest() {
    let mut w = world();
    w.task("- [ ] плохое @2026-12-25\n- [ ] хорошее @2026-12-26\n- [ ] третье @2026-12-27\n");
    w.gateway.fail_create.borrow_mut().push("плохое".into());
    let err = sync(&mut w.store, &w.gateway, now()).unwrap_err();
    assert!(err.to_string().contains("плохое"), "{err}");
    let mut titles = w.gateway.titles();
    titles.sort();
    assert_eq!(titles, ["третье", "хорошее"]);
    // Повтор подхватывает оставшееся.
    w.gateway.fail_create.borrow_mut().clear();
    assert_eq!(w.sync(), report(|r| r.created = 1));
    w.assert_quiet();
}

#[test]
fn concurrent_sync_returns_empty_report() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("verstak.db");
    let mut first = Store::open(&path).unwrap();
    let board = first.create_board("Работа", &[]).unwrap();
    let column = first.board_view(board.id).unwrap().columns[0].column.id;
    let new = NewTask {
        column_id: column,
        title: "T".into(),
        body: "- [ ] a @2026-12-25\n".into(),
        event_key: None,
    };
    first.create_task(&new, now()).unwrap();

    let mut second = Store::open(&path).unwrap();
    let gateway = Fake::default();
    let held = first.try_sync_lock().unwrap();
    assert!(held.is_some());
    assert_eq!(
        sync(&mut second, &gateway, now()).unwrap(),
        SyncReport {
            skipped: true,
            ..SyncReport::default()
        }
    );
    assert!(gateway.titles().is_empty());
    drop(held);
    assert_eq!(sync(&mut second, &gateway, now()).unwrap().created, 1);
}

#[test]
fn merge_rename_here_and_done_there_keeps_both() {
    let mut w = world();
    let t = w.task("- [ ] **a** @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.set(&id, |r| r.done = true);
    w.set_body(t.id, "- [ ] **b** @2026-12-25\n");
    w.sync();
    let (_, r) = w.gateway.only();
    assert_eq!((r.title.as_str(), r.done), ("b", true));
    assert_eq!(w.body(t.id), "- [x] **b** @2026-12-25\n");
    w.assert_quiet();
}

#[test]
fn merge_done_here_and_rename_there_keeps_both_and_markup() {
    let mut w = world();
    let t = w.task("- [ ] **a** x @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.set(&id, |r| r.title = "новое".into());
    w.set_body(t.id, "- [x] **a** x @2026-12-25\n");
    w.sync();
    let (_, r) = w.gateway.only();
    assert_eq!((r.title.as_str(), r.done), ("новое", true));
    assert_eq!(w.body(t.id), "- [x] новое @2026-12-25\n");
    w.assert_quiet();
}

#[test]
fn merge_local_title_keeps_markup_and_takes_remote_due() {
    let mut w = world();
    let t = w.task("- [ ] **a** @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.set(&id, |r| r.due = due("2026-12-30 09:00"));
    w.set_body(t.id, "- [ ] **b** @2026-12-25\n");
    w.sync();
    assert_eq!(w.body(t.id), "- [ ] **b** @2026-12-30 09:00\n");
    assert_eq!(w.gateway.only().1.due, due("2026-12-30 09:00"));
    w.assert_quiet();
}

#[test]
fn user_deleted_reminder_and_changed_due_recreates_in_same_run() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.reminders.borrow_mut().remove(&id);
    w.set_body(t.id, "- [ ] a @2026-12-28\n");
    assert_eq!(
        w.sync(),
        report(|r| {
            r.unlinked = 1;
            r.created = 1;
        })
    );
    assert_eq!(w.gateway.only().1.due, due("2026-12-28"));
    w.assert_quiet();
}

#[test]
fn restoring_the_same_due_after_removal_creates_again() {
    let mut w = world();
    let t = w.task("- [ ] a @2026-12-25\n");
    w.sync();
    let (id, _) = w.gateway.only();
    w.gateway.reminders.borrow_mut().remove(&id);
    w.sync();
    w.assert_quiet();
    w.set_body(t.id, "- [ ] a\n");
    w.assert_quiet();
    w.set_body(t.id, "- [ ] a @2026-12-25\n");
    assert_eq!(w.sync(), report(|r| r.created = 1));
}
