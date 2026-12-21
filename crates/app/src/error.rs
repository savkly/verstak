//! Ошибка команды: `{kind, message}`, как ждёт `ApiError` в интерфейсе.

use serde::Serialize;
use verstak_core::Error;

/// Результат команды.
pub(crate) type CmdResult<T> = std::result::Result<T, CommandError>;

/// Ошибка, которую получает интерфейс.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(crate) struct CommandError {
    kind: &'static str,
    message: String,
}

impl CommandError {
    /// Внутренний сбой приложения (не ошибка ядра).
    pub(crate) fn internal(message: impl Into<String>) -> Self {
        Self {
            kind: "internal",
            message: message.into(),
        }
    }
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_kind_and_message() {
        let error = CommandError::from(Error::Conflict);
        let json = serde_json::to_value(&error).expect("json");
        assert_eq!(json["kind"], "conflict");
        assert_eq!(
            json["message"],
            "задача изменилась в другом месте — обновите её и повторите"
        );
    }

    #[test]
    fn access_error_keeps_hint() {
        let error = CommandError::from(Error::Access("Откройте настройки".into()));
        assert_eq!(error.kind, "access");
        assert_eq!(error.message, "Откройте настройки");
    }
}
