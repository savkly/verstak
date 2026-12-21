//! Синхронизация чекбоксов с «Напоминаниями». Правила — таблица в `docs/DESIGN.md`.

use chrono::NaiveDateTime;

use crate::gateway::{ReminderGateway, ReminderState};
use crate::store::SyncItem;
use crate::{Due, Error, Result, Store, SyncReport};

/// Решение по одному чекбоксу.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncAction {
    /// Ничего не делать.
    Noop,
    /// Создать напоминание и связать с ним чекбокс.
    Create,
    /// Отправить локальное состояние в напоминание.
    Push,
    /// Забрать состояние напоминания в markdown.
    Pull(ReminderState),
    /// Стороны изменились одинаково: обновить только снимок.
    Refresh,
    /// Удалить напоминание и отвязать чекбокс.
    Delete,
    /// Напоминание удалил пользователь: отвязать и не создавать, пока срок тот же.
    Unlink(Option<Due>),
}

/// Решает, что делать с чекбоксом. Чистая функция: ничего не читает и не пишет.
///
/// `remote` — текущее состояние связанного напоминания (`None` — его удалили); для чекбокса без
/// связи не используется.
pub fn plan(item: &SyncItem, remote: Option<&ReminderState>) -> SyncAction {
    let local = &item.local;
    let Some(link) = &item.link else {
        let skip = local.due.is_none()
            || local.done
            || local.title.trim().is_empty()
            || item.suppressed_due == local.due;
        return if skip {
            SyncAction::Noop
        } else {
            SyncAction::Create
        };
    };
    let Some(remote) = remote else {
        return SyncAction::Unlink(local.due);
    };
    let snapshot = &link.synced;
    // Срок убрали здесь, а в снимке он был: напоминание больше не нужно. Если в снимке срока
    // уже нет, его убрали в «Напоминаниях» — само напоминание не трогаем.
    if local.due.is_none() && snapshot.due.is_some() {
        return SyncAction::Delete;
    }
    match (local != snapshot, remote != snapshot) {
        (false, false) => SyncAction::Noop,
        (true, false) => SyncAction::Push,
        (false, true) => SyncAction::Pull(remote.clone()),
        (true, true) if local == remote => SyncAction::Refresh,
        (true, true) => SyncAction::Push,
    }
}

/// Проводит полную двустороннюю синхронизацию.
///
/// Если её уже выполняет другой процесс, возвращает пустой отчёт. Ошибка на одном напоминании не
/// портит остальные: состояние каждого сохраняется сразу, повторный запуск продолжает работу.
/// Сначала удаляются напоминания исчезнувших чекбоксов, потом обходятся чекбоксы; при ошибках
/// возвращается первая из них, когда обработано всё остальное.
pub fn sync(
    store: &mut Store,
    gateway: &dyn ReminderGateway,
    now: NaiveDateTime,
) -> Result<SyncReport> {
    let Some(_lock) = store.try_sync_lock()? else {
        return Ok(SyncReport::default());
    };
    let mut report = SyncReport::default();
    let mut first_error: Option<Error> = None;
    let mut note = |result: Result<()>| {
        if let Err(error) = result {
            first_error.get_or_insert(error);
        }
    };

    for id in store.tombstones()? {
        note(gateway.delete(&id).and_then(|()| {
            store.clear_tombstone(&id)?;
            report.deleted += 1;
            Ok(())
        }));
    }
    for item in store.sync_items()? {
        note(sync_item(store, gateway, &item, now, &mut report));
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(report),
    }
}

fn sync_item(
    store: &mut Store,
    gateway: &dyn ReminderGateway,
    item: &SyncItem,
    now: NaiveDateTime,
    report: &mut SyncReport,
) -> Result<()> {
    let remote = match &item.link {
        Some(link) => gateway.fetch(&link.reminder_id)?,
        None => None,
    };
    execute(
        store,
        gateway,
        item,
        plan(item, remote.as_ref()),
        now,
        report,
    )
}

/// Выполняет решение и сразу сохраняет результат, чтобы сбой дальше не терял сделанное.
fn execute(
    store: &mut Store,
    gateway: &dyn ReminderGateway,
    item: &SyncItem,
    action: SyncAction,
    now: NaiveDateTime,
    report: &mut SyncReport,
) -> Result<()> {
    let reminder_id = item.link.as_ref().map(|l| l.reminder_id.as_str());
    match action {
        SyncAction::Noop => {}
        SyncAction::Create => {
            let id = gateway.create(&item.local, &item.notes)?;
            if let Err(error) = store.link_reminder(item.id, &id, &item.local) {
                // Без записи связи напоминание осиротеет и при следующем запуске задвоится.
                // Если и удаление не вышло, важнее показать исходную ошибку.
                let _ = gateway.delete(&id);
                return Err(error);
            }
            report.created += 1;
        }
        SyncAction::Push => {
            if let Some(id) = reminder_id {
                gateway.update(id, &item.local)?;
                store.link_reminder(item.id, id, &item.local)?;
                report.pushed += 1;
            }
        }
        SyncAction::Pull(remote) => {
            store.apply_remote(item.id, &remote, now)?;
            report.pulled += 1;
        }
        SyncAction::Refresh => {
            if let Some(id) = reminder_id {
                store.link_reminder(item.id, id, &item.local)?;
            }
        }
        SyncAction::Delete => {
            if let Some(id) = reminder_id {
                gateway.delete(id)?;
                store.unlink_reminder(item.id, None)?;
                report.deleted += 1;
            }
        }
        SyncAction::Unlink(suppressed) => {
            store.unlink_reminder(item.id, suppressed)?;
            report.unlinked += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;
    use crate::ItemId;
    use crate::store::ReminderLink;

    fn due(s: &str) -> Option<Due> {
        Some(s.parse().unwrap())
    }
    fn state(title: &str, d: Option<&str>, done: bool) -> ReminderState {
        ReminderState {
            title: title.into(),
            due: d.and_then(due),
            done,
        }
    }
    fn item(local: ReminderState, synced: Option<ReminderState>) -> SyncItem {
        SyncItem {
            id: ItemId(1),
            local,
            link: synced.map(|synced| ReminderLink {
                reminder_id: "r1".into(),
                synced,
            }),
            suppressed_due: None,
            notes: "Доска → Задача (№ 1)".into(),
        }
    }
    fn base() -> ReminderState {
        state("a", Some("2026-12-25"), false)
    }

    #[test]
    fn unlinked_rows() {
        // Есть срок, не выполнен, нет связи → создать.
        assert_eq!(plan(&item(base(), None), None), SyncAction::Create);
        // Выполненный без связи ничего не создаёт.
        assert_eq!(
            plan(&item(state("a", Some("2026-12-25"), true), None), None),
            SyncAction::Noop
        );
        // Пустой текст не создаёт.
        assert_eq!(
            plan(&item(state("  ", Some("2026-12-25"), false), None), None),
            SyncAction::Noop
        );
        // Без срока не создаёт.
        assert_eq!(
            plan(&item(state("a", None, false), None), None),
            SyncAction::Noop
        );
        // Отвязанный пользователем: тот же срок — молчим, другой — создаём.
        let mut it = item(base(), None);
        it.suppressed_due = due("2026-12-25");
        assert_eq!(plan(&it, None), SyncAction::Noop);
        it.suppressed_due = due("2026-12-24");
        assert_eq!(plan(&it, None), SyncAction::Create);
        it.suppressed_due = None;
        assert_eq!(plan(&it, None), SyncAction::Create);
    }

    #[test]
    fn linked_rows() {
        let s = base();
        let changed = state("b", Some("2026-12-25"), false);
        // Равно снимку и удалённому — ничего.
        assert_eq!(
            plan(&item(s.clone(), Some(s.clone())), Some(&s)),
            SyncAction::Noop
        );
        // Локально отличается → отправить.
        assert_eq!(
            plan(&item(changed.clone(), Some(s.clone())), Some(&s)),
            SyncAction::Push
        );
        // Равно снимку, удалённо отличается → забрать.
        assert_eq!(
            plan(&item(s.clone(), Some(s.clone())), Some(&changed)),
            SyncAction::Pull(changed.clone())
        );
        // Обе стороны изменились одинаково → только снимок.
        assert_eq!(
            plan(&item(changed.clone(), Some(s.clone())), Some(&changed)),
            SyncAction::Refresh
        );
        // Обе изменились по-разному → побеждает локальное.
        let other = state("c", Some("2026-12-25"), true);
        assert_eq!(
            plan(&item(changed, Some(s.clone())), Some(&other)),
            SyncAction::Push
        );
    }

    #[test]
    fn linked_deleted_remotely_unlinks_with_current_due() {
        let s = base();
        assert_eq!(
            plan(&item(s.clone(), Some(s.clone())), None),
            SyncAction::Unlink(due("2026-12-25"))
        );
        let moved = state("a", Some("2026-12-30"), false);
        assert_eq!(
            plan(&item(moved, Some(s.clone())), None),
            SyncAction::Unlink(due("2026-12-30"))
        );
        let none = state("a", None, false);
        assert_eq!(plan(&item(none, Some(s)), None), SyncAction::Unlink(None));
    }

    #[test]
    fn local_due_removed_deletes_reminder() {
        let s = base();
        let local = state("a", None, false);
        assert_eq!(
            plan(&item(local.clone(), Some(s.clone())), Some(&s)),
            SyncAction::Delete
        );
        // Даже если удалённо что-то изменилось, локальное решение сильнее.
        let remote = state("z", Some("2026-12-25"), false);
        assert_eq!(
            plan(&item(local, Some(s)), Some(&remote)),
            SyncAction::Delete
        );
    }

    #[test]
    fn due_removed_in_reminders_never_deletes() {
        // Снимок уже без срока (срок убрали в «Напоминаниях» и забрали): напоминание живёт.
        let s = state("a", None, false);
        assert_eq!(
            plan(&item(s.clone(), Some(s.clone())), Some(&s)),
            SyncAction::Noop
        );
        // Забираем сам момент удаления срока: локально срок был, удалённо нет.
        let before = base();
        let remote = state("a", None, false);
        assert_eq!(
            plan(&item(before.clone(), Some(before)), Some(&remote)),
            SyncAction::Pull(remote)
        );
        // Позже в «Напоминаниях» срок вернули — он приходит в markdown.
        let back = state("a", Some("2026-12-26"), false);
        assert_eq!(
            plan(&item(s.clone(), Some(s)), Some(&back)),
            SyncAction::Pull(back)
        );
    }

    /// Минимальная подделка для проверки исполнителя без базы.
    #[derive(Default)]
    struct Fake {
        reminders: RefCell<HashMap<String, ReminderState>>,
    }
    impl ReminderGateway for Fake {
        fn fetch(&self, id: &str) -> Result<Option<ReminderState>> {
            Ok(self.reminders.borrow().get(id).cloned())
        }
        fn create(&self, state: &ReminderState, _notes: &str) -> Result<String> {
            let mut map = self.reminders.borrow_mut();
            let id = format!("r{}", map.len() + 1);
            map.insert(id.clone(), state.clone());
            Ok(id)
        }
        fn update(&self, id: &str, state: &ReminderState) -> Result<()> {
            self.reminders.borrow_mut().insert(id.into(), state.clone());
            Ok(())
        }
        fn delete(&self, id: &str) -> Result<()> {
            self.reminders.borrow_mut().remove(id);
            Ok(())
        }
    }

    #[test]
    fn failed_link_removes_created_reminder() {
        let mut store = Store::open_in_memory().unwrap();
        let gateway = Fake::default();
        // Чекбокса с таким номером в базе нет: запись связи упадёт.
        let it = item(base(), None);
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 21)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        let mut report = SyncReport::default();
        let result = execute(
            &mut store,
            &gateway,
            &it,
            SyncAction::Create,
            now,
            &mut report,
        );
        assert!(result.is_err());
        assert!(gateway.reminders.borrow().is_empty());
        assert_eq!(report, SyncReport::default());
    }
}
