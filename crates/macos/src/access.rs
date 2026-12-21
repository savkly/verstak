//! Доступ к данным: проверка статуса и запрос разрешения.

use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObjectProtocol};
use objc2::sel;
use objc2_event_kit::{EKAuthorizationStatus, EKEntityType, EKEventStore};
use objc2_foundation::NSError;
use verstak_core::{Access, Error, Result};

/// Сколько ждать ответа пользователя на системный запрос.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// Что именно запрашиваем.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Reminders,
    Calendar,
}

impl Kind {
    fn entity(self) -> EKEntityType {
        match self {
            Self::Reminders => EKEntityType::Reminder,
            Self::Calendar => EKEntityType::Event,
        }
    }

    fn denied_message(self) -> String {
        let (what, pane) = match self {
            Self::Reminders => ("«Напоминаниям»", "Напоминания"),
            Self::Calendar => ("«Календарю»", "Календари"),
        };
        format!(
            "Нет доступа к {what}. Откройте Системные настройки → Конфиденциальность и \
             безопасность → {pane} и разрешите доступ этому приложению."
        )
    }
}

/// Переводит статус EventKit в доступ домена. «Только запись» для чтения бесполезна — это отказ.
pub(crate) fn access_from_status(status: EKAuthorizationStatus) -> Access {
    if status == EKAuthorizationStatus::NotDetermined {
        Access::NotDetermined
    } else if status == EKAuthorizationStatus::FullAccess {
        Access::Granted
    } else {
        // Restricted, Denied, WriteOnly и любое неизвестное значение.
        Access::Denied
    }
}

pub(crate) fn access(kind: Kind) -> Access {
    // SAFETY: метод класса без побочных эффектов; не создаёт хранилище и не показывает запросов.
    let status = unsafe { EKEventStore::authorizationStatusForEntityType(kind.entity()) };
    access_from_status(status)
}

/// Создаёт хранилище, запросив доступ, если ещё не спрашивали. Блокирует до ответа (до 120 с).
pub(crate) fn connect(kind: Kind) -> Result<Retained<EKEventStore>> {
    match access(kind) {
        Access::Denied => return Err(Error::Access(kind.denied_message())),
        Access::Granted | Access::NotDetermined => {}
    }
    // SAFETY: обычный `init` класса EKEventStore.
    let store = unsafe { EKEventStore::new() };
    if access(kind) == Access::NotDetermined {
        request(&store, kind)?;
    }
    Ok(store)
}

fn request(store: &EKEventStore, kind: Kind) -> Result<()> {
    // Методы requestFullAccess… появились в macOS 14; в более старой системе их нет.
    let selector = match kind {
        Kind::Reminders => sel!(requestFullAccessToRemindersWithCompletion:),
        Kind::Calendar => sel!(requestFullAccessToEventsWithCompletion:),
    };
    if !store.respondsToSelector(selector) {
        return Err(Error::External(
            "Для доступа к «Напоминаниям» и «Календарю» нужна macOS 14 или новее.".into(),
        ));
    }

    let (sender, receiver) = mpsc::channel::<std::result::Result<bool, String>>();
    let handler: RcBlock<dyn Fn(Bool, *mut NSError)> =
        RcBlock::new(move |granted: Bool, error: *mut NSError| {
            let outcome = if granted.as_bool() {
                Ok(true)
            } else if error.is_null() {
                Ok(false)
            } else {
                // SAFETY: EventKit передаёт в обработчик действительный NSError, который живёт
                // до конца вызова; мы только читаем описание.
                Err(unsafe { &*error }.localizedDescription().to_string())
            };
            // Получатель мог уйти по таймауту — тогда отправлять некому, и это не ошибка.
            let _ = sender.send(outcome);
        });
    let completion = RcBlock::as_ptr(&handler);
    // SAFETY: `completion` указывает на живой блок, который EventKit копирует при вызове;
    // `handler` остаётся владельцем до конца функции. Вызов не блокирует поток.
    unsafe {
        match kind {
            Kind::Reminders => store.requestFullAccessToRemindersWithCompletion(completion),
            Kind::Calendar => store.requestFullAccessToEventsWithCompletion(completion),
        }
    }

    match receiver.recv_timeout(REQUEST_TIMEOUT) {
        Ok(Ok(true)) => Ok(()),
        Ok(Ok(false)) => Err(Error::Access(kind.denied_message())),
        Ok(Err(message)) => Err(Error::Access(format!(
            "{} Причина: {message}",
            kind.denied_message()
        ))),
        Err(_) => Err(Error::Access(
            "Не дождались ответа на запрос доступа. Повторите попытку и ответьте на системный \
             вопрос."
                .into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_mapping() {
        assert_eq!(
            access_from_status(EKAuthorizationStatus::NotDetermined),
            Access::NotDetermined
        );
        assert_eq!(
            access_from_status(EKAuthorizationStatus::FullAccess),
            Access::Granted
        );
        assert_eq!(
            access_from_status(EKAuthorizationStatus::Denied),
            Access::Denied
        );
        assert_eq!(
            access_from_status(EKAuthorizationStatus::Restricted),
            Access::Denied
        );
        assert_eq!(
            access_from_status(EKAuthorizationStatus::WriteOnly),
            Access::Denied
        );
    }

    #[test]
    fn denied_message_points_to_settings() {
        let text = Kind::Reminders.denied_message();
        assert!(text.contains("Конфиденциальность и безопасность → Напоминания"));
        assert!(
            Kind::Calendar
                .denied_message()
                .contains("безопасность → Календари")
        );
    }
}
