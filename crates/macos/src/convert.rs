//! Чистые преобразования между типами EventKit и доменом. Не обращаются к EventKit, поэтому
//! проверяются тестами без доступа к «Напоминаниям» и «Календарю».

use chrono::{Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike};
use verstak_core::Due;

/// Значение `NSDateComponentUndefined`: компонента не задана.
pub(crate) const UNDEFINED: isize = isize::MAX;

/// Срок, разложенный на компоненты `NSDateComponents`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DueParts {
    pub year: isize,
    pub month: isize,
    pub day: isize,
    /// Час и минута; `None` — срок без времени.
    pub time: Option<(isize, isize)>,
}

/// Раскладывает срок на год, месяц, день и (при наличии) час с минутой.
pub(crate) fn due_to_parts(due: Due) -> DueParts {
    use chrono::Datelike;
    DueParts {
        year: due.date.year() as isize,
        month: due.date.month() as isize,
        day: due.date.day() as isize,
        time: due
            .time
            .map(|time| (time.hour() as isize, time.minute() as isize)),
    }
}

/// Собирает срок из компонентов; год, месяц или день не заданы — срока нет.
///
/// Час не задан — срок без времени; час задан, а минута нет — минута 0.
pub(crate) fn parts_to_due(
    year: isize,
    month: isize,
    day: isize,
    hour: isize,
    minute: isize,
) -> Option<Due> {
    if [year, month, day].contains(&UNDEFINED) {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(
        i32::try_from(year).ok()?,
        u32::try_from(month).ok()?,
        u32::try_from(day).ok()?,
    )?;
    let time = if hour == UNDEFINED {
        None
    } else {
        let minute = if minute == UNDEFINED { 0 } else { minute };
        Some(NaiveTime::from_hms_opt(
            u32::try_from(hour).ok()?,
            u32::try_from(minute).ok()?,
            0,
        )?)
    };
    Some(Due { date, time })
}

/// Момент срока со временем в местном поясе — для абсолютного будильника.
pub(crate) fn due_moment(due: Due) -> Option<NaiveDateTime> {
    due.time.map(|time| due.date.and_time(time))
}

/// Местное время → секунды Unix. Несуществующее время (переход на летнее) сдвигается на час
/// вперёд, неоднозначное (обратный переход) берётся раннее.
pub(crate) fn local_to_unix(moment: NaiveDateTime) -> Option<f64> {
    let resolve = |moment: NaiveDateTime| match chrono::Local.from_local_datetime(&moment) {
        LocalResult::Single(value) => Some(value),
        LocalResult::Ambiguous(earliest, _) => Some(earliest),
        LocalResult::None => None,
    };
    let value = resolve(moment).or_else(|| resolve(moment + Duration::hours(1)))?;
    Some(value.timestamp() as f64)
}

/// Секунды Unix → местное время, с отбрасыванием долей секунды.
pub(crate) fn unix_to_local(seconds: f64) -> Option<NaiveDateTime> {
    if !seconds.is_finite() {
        return None;
    }
    let whole = seconds.floor();
    chrono::DateTime::from_timestamp(whole as i64, 0)
        .map(|utc| utc.with_timezone(&chrono::Local).naive_local())
}

/// Ключ конкретного повторения встречи: `<идентификатор>|<начало>`.
///
/// Начало — в UTC с `Z` (`2026-12-25T12:00:00Z`), чтобы ключ не менялся при смене пояса. У события
/// на весь день — просто местная дата (`2026-12-25`): оно не привязано к поясу.
pub(crate) fn event_key(
    identifier: &str,
    start_seconds: f64,
    start_local: NaiveDateTime,
    all_day: bool,
) -> Option<String> {
    if all_day {
        return Some(format!("{identifier}|{}", start_local.format("%Y-%m-%d")));
    }
    let utc = chrono::DateTime::from_timestamp(start_seconds.floor() as i64, 0)?;
    Some(format!("{identifier}|{}", utc.format("%Y-%m-%dT%H:%M:%SZ")))
}

/// Подпись участника: имя, а если его нет — адрес из `mailto:`. Пустое — `None`.
pub(crate) fn attendee_label(name: Option<&str>, url: Option<&str>) -> Option<String> {
    let clean = |text: &str| {
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    if let Some(label) = name.and_then(clean) {
        return Some(label);
    }
    let url = url?.trim();
    let prefix = url.get(..7)?;
    if prefix.eq_ignore_ascii_case("mailto:") {
        url.get(7..).and_then(clean)
    } else {
        None
    }
}

/// Пустая строка → `None`; иначе строка без изменений.
pub(crate) fn non_empty(text: &str) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.to_owned())
}

/// `EKEventStatusCanceled`.
const EVENT_STATUS_CANCELED: isize = 3;
/// `EKParticipantStatusDeclined`.
const PARTICIPANT_DECLINED: isize = 3;

/// Событие отменено организатором.
pub(crate) fn is_canceled(status: isize) -> bool {
    status == EVENT_STATUS_CANCELED
}

/// Пользователь отказался от участия: среди участников «это я» со статусом «отклонил».
pub(crate) fn declined_by_user(participants: &[(bool, isize)]) -> bool {
    participants
        .iter()
        .any(|&(is_me, status)| is_me && status == PARTICIPANT_DECLINED)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("дата в тесте")
    }

    #[test]
    fn parts_roundtrip_with_time() {
        let value = Due {
            date: date(2026, 12, 25),
            time: NaiveTime::from_hms_opt(15, 30, 0),
        };
        let parts = due_to_parts(value);
        assert_eq!(
            parts,
            DueParts {
                year: 2026,
                month: 12,
                day: 25,
                time: Some((15, 30))
            }
        );
        assert_eq!(parts_to_due(2026, 12, 25, 15, 30), Some(value));
    }

    #[test]
    fn parts_without_time_stay_date_only() {
        let value = Due {
            date: date(2026, 1, 2),
            time: None,
        };
        assert_eq!(due_to_parts(value).time, None);
        assert_eq!(parts_to_due(2026, 1, 2, UNDEFINED, UNDEFINED), Some(value));
    }

    #[test]
    fn undefined_minute_means_zero() {
        let value = parts_to_due(2026, 1, 2, 9, UNDEFINED).expect("срок");
        assert_eq!(value.time, NaiveTime::from_hms_opt(9, 0, 0));
    }

    #[test]
    fn undefined_or_invalid_date_is_no_due() {
        assert_eq!(parts_to_due(UNDEFINED, 1, 2, 9, 0), None);
        assert_eq!(parts_to_due(2026, UNDEFINED, 2, 9, 0), None);
        assert_eq!(parts_to_due(2026, 1, UNDEFINED, 9, 0), None);
        assert_eq!(parts_to_due(2026, 13, 2, 9, 0), None);
        assert_eq!(parts_to_due(2026, 2, 30, 9, 0), None);
        assert_eq!(parts_to_due(2026, 1, 2, 25, 0), None);
        assert_eq!(parts_to_due(2026, 1, 2, -1, 0), None);
    }

    #[test]
    fn moment_only_with_time() {
        let no_time = Due {
            date: date(2026, 12, 25),
            time: None,
        };
        assert_eq!(due_moment(no_time), None);
        let moment = due_moment(Due {
            date: date(2026, 12, 25),
            time: NaiveTime::from_hms_opt(15, 0, 0),
        });
        assert_eq!(
            moment,
            Some(date(2026, 12, 25).and_hms_opt(15, 0, 0).expect("время"))
        );
    }

    #[test]
    fn unix_roundtrip_is_local() {
        let moment = date(2026, 7, 1).and_hms_opt(10, 20, 30).expect("время");
        let seconds = local_to_unix(moment).expect("секунды");
        assert_eq!(unix_to_local(seconds), Some(moment));
        // Доли секунды отбрасываются, а не округляются вверх.
        assert_eq!(unix_to_local(seconds + 0.9), Some(moment));
    }

    #[test]
    fn unix_rejects_nan() {
        assert_eq!(unix_to_local(f64::NAN), None);
        assert_eq!(unix_to_local(f64::INFINITY), None);
    }

    #[test]
    fn key_has_identifier_and_utc_start() {
        let local = date(2026, 12, 25).and_hms_opt(9, 5, 0).expect("время");
        // 2026-12-25T12:00:00Z
        let key = event_key("ABC:123", 1_798_200_000.0, local, false);
        assert_eq!(key.as_deref(), Some("ABC:123|2026-12-25T12:00:00Z"));
    }

    #[test]
    fn all_day_key_is_date_only() {
        let local = date(2026, 12, 25).and_hms_opt(0, 0, 0).expect("время");
        let key = event_key("ABC", 1_798_156_800.0, local, true);
        assert_eq!(key.as_deref(), Some("ABC|2026-12-25"));
    }

    #[test]
    fn attendee_prefers_name() {
        assert_eq!(
            attendee_label(Some(" Анна "), Some("mailto:a@x.ru")),
            Some("Анна".into())
        );
    }

    #[test]
    fn attendee_falls_back_to_mailto() {
        assert_eq!(
            attendee_label(None, Some("mailto:a@x.ru")),
            Some("a@x.ru".into())
        );
        assert_eq!(
            attendee_label(Some("  "), Some("MAILTO:b@x.ru")),
            Some("b@x.ru".into())
        );
    }

    #[test]
    fn attendee_without_name_or_mail_is_skipped() {
        assert_eq!(attendee_label(None, Some("mailto:")), None);
        assert_eq!(attendee_label(None, Some("/principal/123")), None);
        assert_eq!(attendee_label(Some(""), None), None);
        assert_eq!(attendee_label(None, Some("é")), None);
    }

    #[test]
    fn empty_text_is_none() {
        assert_eq!(non_empty("  \n"), None);
        assert_eq!(non_empty("Зал 5"), Some("Зал 5".into()));
    }

    #[test]
    fn canceled_and_declined() {
        assert!(is_canceled(3));
        assert!(!is_canceled(1));
        assert!(declined_by_user(&[(false, 1), (true, 3)]));
        assert!(!declined_by_user(&[(false, 3), (true, 2)]));
        assert!(!declined_by_user(&[]));
    }
}
