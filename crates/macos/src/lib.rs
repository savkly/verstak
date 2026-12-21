//! «Напоминания» и «Календарь» macOS через EventKit. Единственный крейт с `unsafe`.
//!
//! Требуется macOS 14 или новее: используются методы `requestFullAccessTo…`. Тесты крейта не
//! создают `EKEventStore` и не запрашивают доступ — проверяются только чистые преобразования.
//!
//! Процесс, который вызывает `connect()`, должен иметь в Info.plist описания
//! `NSRemindersFullAccessUsageDescription` и `NSCalendarsFullAccessUsageDescription`.

mod access;
mod calendar;
mod convert;
mod reminders;

use verstak_core::Access;

pub use calendar::Calendar;
pub use reminders::Reminders;

/// Выполняет работу с EventKit и сразу освобождает её временные объекты Objective-C.
///
/// Нужна в долгоживущих потоках: без пула такие объекты копились бы до завершения потока.
pub fn with_pool<T>(work: impl FnOnce() -> T) -> T {
    objc2::rc::autoreleasepool(|_| work())
}

/// Доступ к «Напоминаниям» без запроса.
pub fn reminders_access() -> Access {
    access::access(access::Kind::Reminders)
}

/// Доступ к «Календарю» без запроса. Режим «только запись» считается отказом.
pub fn calendar_access() -> Access {
    access::access(access::Kind::Calendar)
}
