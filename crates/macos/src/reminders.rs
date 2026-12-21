//! «Напоминания»: список «Верстак» и операции над его напоминаниями.

use objc2::rc::Retained;
use objc2_event_kit::{EKAlarm, EKCalendar, EKEntityType, EKEventStore, EKReminder, EKSourceType};
use objc2_foundation::{
    NSCalendar, NSCalendarIdentifierGregorian, NSDate, NSDateComponents, NSError, NSString,
};
use verstak_core::gateway::{ReminderGateway, ReminderState};
use verstak_core::{Due, Error, Result};

use crate::access::{self, Kind};
use crate::convert::{self, UNDEFINED};

/// Название списка в «Напоминаниях».
const LIST_NAME: &str = "Верстак";

/// «Напоминания», список «Верстак». Не передаётся между потоками.
#[derive(Debug)]
pub struct Reminders {
    store: Retained<EKEventStore>,
    list: Retained<EKCalendar>,
    list_id: String,
}

fn external(context: &str, error: &NSError) -> Error {
    Error::External(format!("{context}: {}", error.localizedDescription()))
}

impl Reminders {
    /// При необходимости запрашивает доступ (блокирует до ответа) и находит или создаёт список.
    /// Нужна macOS 14 или новее. Нельзя вызывать в главном потоке приложения.
    pub fn connect() -> Result<Self> {
        let store = access::connect(Kind::Reminders)?;
        let list = find_or_create_list(&store)?;
        // SAFETY: читаем строковое свойство живого объекта.
        let list_id = unsafe { list.calendarIdentifier() }.to_string();
        Ok(Self {
            store,
            list,
            list_id,
        })
    }

    /// Напоминание по идентификатору, если оно существует и лежит в нашем списке.
    fn find(&self, id: &str) -> Option<Retained<EKReminder>> {
        // SAFETY: запрос по идентификатору в хранилище, которым владеем.
        let item = unsafe {
            self.store
                .calendarItemWithIdentifier(&NSString::from_str(id))
        }?;
        let reminder = item.downcast::<EKReminder>().ok()?;
        // SAFETY: читаем свойство живого объекта.
        let calendar = unsafe { reminder.calendar() }?;
        // SAFETY: читаем строковое свойство живого объекта.
        let in_list = unsafe { calendar.calendarIdentifier() }.to_string() == self.list_id;
        in_list.then_some(reminder)
    }

    fn save(&self, reminder: &EKReminder) -> Result<()> {
        // SAFETY: напоминание получено из этого же хранилища (иначе EventKit бросает исключение).
        unsafe { self.store.saveReminder_commit_error(reminder, true) }
            .map_err(|error| external("Не удалось сохранить напоминание", &error))
    }
}

fn find_or_create_list(store: &EKEventStore) -> Result<Retained<EKCalendar>> {
    // SAFETY: запрос списков в хранилище, к которому уже есть доступ.
    let calendars = unsafe { store.calendarsForEntityType(EKEntityType::Reminder) };
    for calendar in calendars.iter() {
        // SAFETY: читаем строковое свойство живого объекта.
        if unsafe { calendar.title() }.to_string() == LIST_NAME {
            return Ok(calendar);
        }
    }

    // SAFETY: создаём новый список в этом же хранилище.
    let list =
        unsafe { EKCalendar::calendarForEntityType_eventStore(EKEntityType::Reminder, store) };
    // SAFETY: свойства свежесозданного объекта.
    unsafe { list.setTitle(&NSString::from_str(LIST_NAME)) };
    let source = pick_source(store).ok_or_else(|| {
        Error::External(
            "Не нашли учётную запись, в которой можно создать список «Верстак» в «Напоминаниях»."
                .into(),
        )
    })?;
    // SAFETY: источник получен из этого же хранилища.
    unsafe { list.setSource(Some(&source)) };
    // SAFETY: список создан в этом хранилище.
    unsafe { store.saveCalendar_commit_error(&list, true) }
        .map_err(|error| external("Не удалось создать список «Верстак»", &error))?;
    Ok(list)
}

/// Источник для нового списка: как у списка по умолчанию, иначе локальный, иначе любой, где уже
/// есть списки напоминаний.
fn pick_source(store: &EKEventStore) -> Option<Retained<objc2_event_kit::EKSource>> {
    // SAFETY: запросы чтения к хранилищу.
    let default_source = unsafe { store.defaultCalendarForNewReminders() }
        .and_then(|calendar| unsafe { calendar.source() });
    if default_source.is_some() {
        return default_source;
    }
    // SAFETY: запрос чтения к хранилищу.
    let sources = unsafe { store.sources() };
    let local = sources
        .iter()
        // SAFETY: читаем свойство живого объекта.
        .find(|source| unsafe { source.sourceType() } == EKSourceType::Local);
    if local.is_some() {
        return local;
    }
    sources.iter().find(|source| {
        // SAFETY: читаем свойство живого объекта.
        unsafe { source.calendarsForEntityType(EKEntityType::Reminder) }.count() > 0
    })
}

/// Срок напоминания; компоненты без года, месяца или дня срока не дают.
fn read_due(reminder: &EKReminder) -> Option<Due> {
    // SAFETY: читаем свойство живого объекта.
    let components = unsafe { reminder.dueDateComponents() }?;
    convert::parts_to_due(
        components.year(),
        components.month(),
        components.day(),
        components.hour(),
        components.minute(),
    )
}

fn read_state(reminder: &EKReminder) -> ReminderState {
    ReminderState {
        // SAFETY: читаем свойства живого объекта.
        title: unsafe { reminder.title() }.to_string(),
        due: read_due(reminder),
        // SAFETY: читаем свойство живого объекта.
        done: unsafe { reminder.isCompleted() },
    }
}

fn components_for(due: Due) -> Retained<NSDateComponents> {
    let parts = convert::due_to_parts(due);
    let components = NSDateComponents::new();
    // SAFETY: идентификатор — системная константа.
    let gregorian = NSCalendar::calendarWithIdentifier(unsafe { NSCalendarIdentifierGregorian });
    components.setCalendar(gregorian.as_deref());
    components.setYear(parts.year);
    components.setMonth(parts.month);
    components.setDay(parts.day);
    if let Some((hour, minute)) = parts.time {
        components.setHour(hour);
        components.setMinute(minute);
    } else {
        components.setHour(UNDEFINED);
        components.setMinute(UNDEFINED);
    }
    components
}

/// Оставляет ровно один абсолютный будильник на момент срока (или ни одного, если срока со
/// временем нет). Будильники без абсолютной даты — пользовательские, их не трогаем.
fn sync_alarm(reminder: &EKReminder, due: Option<Due>) -> Result<()> {
    let target = match due.and_then(convert::due_moment) {
        Some(moment) => Some(convert::local_to_unix(moment).ok_or_else(|| {
            Error::Invalid(format!("время {moment} не существует в местном поясе"))
        })?),
        None => None,
    };
    let mut kept = false;
    // SAFETY: читаем свойство живого объекта.
    let alarms = unsafe { reminder.alarms() };
    for alarm in alarms.iter().flat_map(|list| list.iter()) {
        // SAFETY: читаем свойство живого объекта.
        let Some(date) = (unsafe { alarm.absoluteDate() }) else {
            continue;
        };
        let matches =
            target.is_some_and(|seconds| (date.timeIntervalSince1970() - seconds).abs() < 1.0);
        if matches && !kept {
            kept = true;
        } else {
            // SAFETY: убираем будильник из этого же напоминания.
            unsafe { reminder.removeAlarm(&alarm) };
        }
    }
    if let (Some(seconds), false) = (target, kept) {
        let date = NSDate::dateWithTimeIntervalSince1970(seconds);
        // SAFETY: создаём новый будильник и добавляем его напоминанию.
        unsafe {
            let alarm = EKAlarm::alarmWithAbsoluteDate(&date);
            reminder.addAlarm(&alarm);
        }
    }
    Ok(())
}

/// Приводит напоминание к нужному состоянию, меняя только отличающееся.
fn apply(reminder: &EKReminder, state: &ReminderState) -> Result<()> {
    let current = read_state(reminder);
    if current.title != state.title {
        // SAFETY: меняем свойство живого объекта.
        unsafe { reminder.setTitle(Some(&NSString::from_str(&state.title))) };
    }
    if current.due != state.due {
        let components = state.due.map(components_for);
        // SAFETY: меняем свойство живого объекта.
        unsafe { reminder.setDueDateComponents(components.as_deref()) };
    }
    // Без будильника система не покажет уведомление, поэтому он следует за сроком.
    sync_alarm(reminder, state.due)?;
    if current.done != state.done {
        // SAFETY: меняем свойство живого объекта.
        unsafe { reminder.setCompleted(state.done) };
    }
    Ok(())
}

impl ReminderGateway for Reminders {
    fn fetch(&self, id: &str) -> Result<Option<ReminderState>> {
        Ok(self.find(id).map(|reminder| read_state(&reminder)))
    }

    fn create(&self, state: &ReminderState, notes: &str) -> Result<String> {
        // SAFETY: новое напоминание создаётся в нашем хранилище и списке.
        let reminder = unsafe { EKReminder::reminderWithEventStore(&self.store) };
        // SAFETY: список из этого же хранилища; свойства свежесозданного объекта.
        unsafe {
            reminder.setCalendar(Some(&self.list));
            reminder.setTitle(Some(&NSString::from_str(&state.title)));
            reminder.setNotes(Some(&NSString::from_str(notes)));
        }
        apply(&reminder, state)?;
        self.save(&reminder)?;
        // SAFETY: читаем свойство сохранённого объекта.
        Ok(unsafe { reminder.calendarItemIdentifier() }.to_string())
    }

    fn update(&self, id: &str, state: &ReminderState) -> Result<()> {
        let reminder = self
            .find(id)
            .ok_or_else(|| Error::NotFound(format!("напоминание {id} не найдено")))?;
        apply(&reminder, state)?;
        // SAFETY: читаем признак изменений у живого объекта.
        if unsafe { reminder.hasChanges() } {
            self.save(&reminder)?;
        }
        Ok(())
    }

    fn delete(&self, id: &str) -> Result<()> {
        let Some(reminder) = self.find(id) else {
            return Ok(());
        };
        // SAFETY: напоминание получено из этого же хранилища.
        unsafe { self.store.removeReminder_commit_error(&reminder, true) }
            .map_err(|error| external("Не удалось удалить напоминание", &error))
    }
}
