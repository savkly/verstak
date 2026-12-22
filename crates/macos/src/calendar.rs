//! «Календарь»: чтение событий.

use chrono::NaiveDateTime;
use objc2::rc::Retained;
use objc2_event_kit::{EKEvent, EKEventStore};
use objc2_foundation::NSDate;
use verstak_core::gateway::CalendarGateway;
use verstak_core::{CalendarEvent, Error, Result};

use crate::access::{self, Kind};
use crate::convert;

/// «Календарь», только чтение. Не передаётся между потоками.
#[derive(Debug)]
pub struct Calendar {
    store: Retained<EKEventStore>,
}

impl Calendar {
    /// При необходимости запрашивает доступ (блокирует до ответа).
    /// Нужна macOS 14 или новее. Нельзя вызывать в главном потоке приложения.
    pub fn connect() -> Result<Self> {
        Ok(Self {
            store: access::connect(Kind::Calendar)?,
        })
    }
}

fn date_of(moment: NaiveDateTime) -> Result<Retained<NSDate>> {
    let seconds = convert::local_to_unix(moment)
        .ok_or_else(|| Error::Invalid(format!("время {moment} не существует в местном поясе")))?;
    Ok(NSDate::dateWithTimeIntervalSince1970(seconds))
}

/// Переводит событие EventKit в домен; `None` — событие надо пропустить.
fn convert_event(event: &EKEvent) -> Option<CalendarEvent> {
    // SAFETY: читаем свойства живого объекта.
    let (status, participants) = unsafe {
        let participants: Vec<(bool, isize)> = event
            .attendees()
            .iter()
            .flat_map(|list| list.iter())
            .map(|person| (person.isCurrentUser(), person.participantStatus().0))
            .collect();
        (event.status().0, participants)
    };
    if convert::is_canceled(status) || convert::declined_by_user(&participants) {
        return None;
    }

    // SAFETY: читаем свойства живого объекта.
    let (start, end) = unsafe { (event.startDate(), event.endDate()) };
    let start_seconds = start.timeIntervalSince1970();
    let start = convert::unix_to_local(start_seconds)?;
    let end = convert::unix_to_local(end.timeIntervalSince1970())?;

    // SAFETY: читаем свойства живого объекта.
    let identifier = unsafe { event.eventIdentifier() }
        .unwrap_or_else(|| unsafe { event.calendarItemIdentifier() })
        .to_string();

    // SAFETY: читаем свойства живого объекта.
    let (title, all_day, location, url, notes, calendar, attendees) = unsafe {
        let attendees = event
            .attendees()
            .iter()
            .flat_map(|list| list.iter())
            .filter_map(|person| {
                let name = person.name().map(|name| name.to_string());
                let url = person.URL().absoluteString().map(|url| url.to_string());
                convert::attendee_label(name.as_deref(), url.as_deref())
            })
            .collect::<Vec<_>>();
        (
            event.title().to_string(),
            event.isAllDay(),
            event.location().map(|text| text.to_string()),
            event
                .URL()
                .and_then(|url| url.absoluteString())
                .map(|url| url.to_string()),
            event.notes().map(|text| text.to_string()),
            event
                .calendar()
                .map(|calendar| calendar.title().to_string())
                .unwrap_or_default(),
            attendees,
        )
    };

    Some(CalendarEvent {
        key: convert::event_key(&identifier, start_seconds, start, all_day)?,
        title,
        start,
        end,
        all_day,
        location: location.and_then(|text| convert::non_empty(&text)),
        url: url.and_then(|text| convert::non_empty(&text)),
        notes: notes.and_then(|text| convert::non_empty(&text)),
        attendees,
        calendar,
    })
}

impl CalendarGateway for Calendar {
    fn events(&self, from: NaiveDateTime, to: NaiveDateTime) -> Result<Vec<CalendarEvent>> {
        let start = date_of(from)?;
        let end = date_of(to)?;
        // SAFETY: предикат и выборка выполняются в нашем хранилище; `None` — все календари.
        let found = unsafe {
            let predicate = self
                .store
                .predicateForEventsWithStartDate_endDate_calendars(&start, &end, None);
            self.store.eventsMatchingPredicate(&predicate)
        };
        let mut events: Vec<CalendarEvent> =
            found.iter().filter_map(|e| convert_event(&e)).collect();
        events.sort_by(|a, b| {
            a.start
                .cmp(&b.start)
                .then_with(|| a.end.cmp(&b.end))
                .then_with(|| a.key.cmp(&b.key))
        });
        Ok(events)
    }
}
